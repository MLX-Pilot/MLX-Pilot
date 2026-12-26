"""Private oMLX worker lifecycle, with fake token IDs, tensors and processes."""
import asyncio
from contextlib import ExitStack, redirect_stdout, suppress
import io
import json
from pathlib import Path
import signal
import sys
import tempfile
from types import SimpleNamespace as NS
import unittest
from unittest.mock import AsyncMock, Mock, patch

import evidence
import qwen_window
import serve
import replay
import staged


class InvalidRequest(ValueError):
    def __init__(self, message, *, field):
        self.field = field
        super().__init__(message)


class Worker(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        self.log = stack.enter_context(redirect_stdout(io.StringIO()))
        self.loader = NS(materialize_lazy_state=Mock(return_value="loaded"))
        self.mx = NS(eval=Mock(), get_peak_memory=lambda: 4096)
        self.effective = Mock(return_value=4096)
        self.submitted = []
        self.checked = []
        self.engine_started = asyncio.Event()
        self.release_start = asyncio.Event()
        self.pool_cancelled = asyncio.Event()

        class Engine:
            async def start(engine):
                self.engine_started.set()
                await self.release_start.wait()
                return self.loader.materialize_lazy_state(self.model)

            async def preflight_chat(engine, messages, **kwargs):
                await asyncio.sleep(0)
                # Simulate the template, including system and reasoning markers.
                return await engine._preflight_or_raise_with_eviction(
                    None, num_prompt_tokens=len(messages) + 24, request_id=None)

            async def _preflight_or_raise_with_eviction(engine, scheduler, *, num_prompt_tokens, request_id):
                self.checked.append(num_prompt_tokens)

        class EnginePool:
            @staticmethod
            async def _start_engine(engine):
                # Like oMLX 0.8.7, shield the inner load and only stop the
                # unregistered engine once the loader thread has returned.
                task = asyncio.create_task(engine.start())
                try:
                    while not task.done():
                        try:
                            await asyncio.shield(task)
                        except asyncio.CancelledError:
                            self.pool_cancelled.set()
                finally:
                    if self.pool_cancelled.is_set():
                        with suppress(Exception, asyncio.CancelledError):
                            task.result()
                        await engine.stop()
                        raise asyncio.CancelledError
                return task.result()

        class Scheduler:
            _turboquant_kv_bits = None

            def _resolve_generation_prompt_start(scheduler, request):
                self.submitted.append(request)

        self.engine = Engine()
        self.engine.stop = AsyncMock()
        self.pool = EnginePool()
        self.scheduler = Scheduler()
        self.cli = Mock()
        stack.enter_context(patch.dict(sys.modules, {
            "mlx": NS(core=self.mx), "mlx.core": self.mx,
            "mlx.utils": NS(tree_flatten=enumerate),
            "omlx.cli": NS(main=self.cli),
            "omlx.utils": NS(model_loading=self.loader),
            "omlx.patches": NS(moe_expert_offload=NS(materialize_offload_state=Mock())),
            "omlx.engine.vlm": NS(VLMBatchedEngine=Engine),
            "omlx.engine_pool": NS(EnginePool=EnginePool),
            "omlx.scheduler": NS(Scheduler=Scheduler),
            "omlx.exceptions": NS(InvalidRequestError=InvalidRequest),
            "omlx.server": NS(get_max_context_window=self.effective),
        }))
        stack.enter_context(patch.object(staged, "_pressure", return_value=1))
        stack.enter_context(patch.object(staged, "_verify"))
        self.plan = dict(action="load", context=4096, chunk_bytes=64 << 20, manual_chunk=False,
                         largest_tensor_bytes=64, resident_bytes=128, resident_slots=256,
                         estimated_peak_bytes=128 << 20, budget_bytes=512 << 20, kv_bits=16)
        self.model = NS(parameters=lambda: [NS(nbytes=64), NS(nbytes=64)])

    def submit(self, prompt, output, thinking_budget=None):
        req = NS(prompt_token_ids=[1] * prompt, num_prompt_tokens=1,
                 sampling_params=NS(max_tokens=output, thinking_budget=thinking_budget))
        self.scheduler._resolve_generation_prompt_start(req)
        return req

    async def test_private_launch_rechecks_then_submits_exact_window(self):
        args = NS(profile="base", weights=None, port=1234, chunked_load=False)
        fresh = dict(self.plan, manual_chunk=True, budget_bytes=256 << 20)

        def main():
            self.assertEqual(self.loader.materialize_lazy_state(self.model), "loaded")
            request = self.submit(1024, 3072, thinking_budget=2048)
            self.assertEqual(self.submitted, [request])
            self.assertEqual(request.sampling_params.thinking_budget, 2048)

        self.cli.side_effect = main
        with patch.object(serve, "settings"), patch.object(serve, "inventory", return_value={"bits": 3}), \
                patch.object(qwen_window, "verify_release") as verify, patch.object(sys, "argv", []), \
                patch.object(serve, "memory_plan", return_value=fresh) as refresh:
            serve.launch(Path("."), args, self.plan)
        verify.assert_called_once()
        refresh.assert_called_once_with(args, self.plan)
        self.effective.assert_called_once_with(serve.MODEL)
        lines = self.log.getvalue().splitlines()
        self.assertEqual([line.split()[0] for line in lines], ["Q4_STAGED", "Q4_CONTEXT"])
        stage = json.loads(lines[0].split(" ", 1)[1])
        self.assertEqual(stage["budget_bytes"], 256 << 20)
        self.assertEqual(evidence.parse(self.log.getvalue(), [])["metadata"]["staged"], stage)
        self.assertEqual(json.loads(lines[1].split(" ", 1)[1]),
                         dict(prompt_tokens=1024, max_tokens=3072, context=4096))

    async def test_affine_fallback_rejected_before_queue_insertion(self):
        cancelled = qwen_window.register(4096, serve.MODEL, 8)
        self.scheduler._turboquant_kv_bits = 8.0
        self.scheduler._turboquant_kv_scheme = "affine8"
        self.scheduler._turboquant_skip_last = True
        self.submit(1, 1)
        self.scheduler._turboquant_kv_bits = None
        with self.assertRaisesRegex(RuntimeError, "effective oMLX KV"):
            self.submit(1, 1)
        self.assertTrue(cancelled.is_set())
        self.assertEqual(len(self.submitted), 1)

    async def test_preflight_uses_template_and_keeps_concurrent_caps_separate(self):
        qwen_window.register(4096, serve.MODEL)
        a, b = await asyncio.gather(
            self.engine.preflight_chat([1] * 1000, max_tokens=3072),
            self.engine.preflight_chat([1] * 1000, max_tokens=3073),
            return_exceptions=True)
        self.assertIsNone(a)
        self.assertIsInstance(b, InvalidRequest)
        self.assertEqual(self.checked, [1024])
        # Plain completions have no cap in early preflight. The scheduler
        # checks them at the authoritative point with the real token IDs.
        await self.engine._preflight_or_raise_with_eviction(None, num_prompt_tokens=4096, request_id=None)
        with self.assertRaises(InvalidRequest):
            self.submit(4096, 1)
        self.assertFalse(self.submitted)

    async def test_direct_clamped_or_invalid_requests_never_reach_generation(self):
        qwen_window.register(4096, serve.MODEL)
        for limit, output in ((3072, 2049), (8192, 3073), (None, 1), (4096, None),
                              (4096, -1), (4096, True), (4096, 0), (4096, 1.1)):
            self.effective.return_value = limit
            with self.subTest(limit=limit, output=output), self.assertRaises(InvalidRequest):
                self.submit(1024, output)
        self.assertFalse(self.submitted)

    async def test_cancelled_start_stops_executor_and_does_not_retry(self):
        cancelled = qwen_window.register(4096, serve.MODEL)
        staged.register(self.plan, cancelled=cancelled)
        task = asyncio.create_task(self.engine.start())
        await self.engine_started.wait()
        task.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await task
        with self.assertRaisesRegex(RuntimeError, "cancelled"):
            self.loader.materialize_lazy_state(self.model)
        with self.assertRaisesRegex(RuntimeError, "restart"):
            await self.engine.start()
        with self.assertRaisesRegex(RuntimeError, "restart"):
            self.submit(64, 512)
        self.assertFalse(self.submitted)
        self.mx.eval.assert_not_called()
        self.assertIn("Q4_LOAD_FAILED CancelledError", self.log.getvalue())

    async def test_cancelled_acquisition_signals_shielded_loader_before_drain(self):
        cancelled = qwen_window.register(4096, serve.MODEL)
        staged.register(self.plan, cancelled=cancelled)
        acquisition = asyncio.create_task(self.pool._start_engine(self.engine))
        try:
            await asyncio.wait_for(self.engine_started.wait(), timeout=1)
            acquisition.cancel()
            await asyncio.wait_for(self.pool_cancelled.wait(), timeout=1)
            self.assertTrue(cancelled.is_set())
            self.assertFalse(acquisition.done())
            self.engine.stop.assert_not_awaited()
        finally:
            self.release_start.set()
        with self.assertRaises(asyncio.CancelledError):
            await acquisition
        self.engine.stop.assert_awaited_once()
        self.mx.eval.assert_not_called()
        self.assertNotIn("Q4_STAGED", self.log.getvalue())

    async def test_cancelled_as_acquisition_finishes_stops_unregistered_engine(self):
        async def complete(engine):
            asyncio.get_running_loop().call_soon(acquisition.cancel)

        type(self.pool)._start_engine = staticmethod(complete)
        cancelled = qwen_window.register(4096, serve.MODEL)
        acquisition = asyncio.create_task(self.pool._start_engine(self.engine))
        with self.assertRaises(asyncio.CancelledError):
            await acquisition
        self.assertTrue(cancelled.is_set())
        self.engine.stop.assert_awaited_once()

    async def test_successful_acquisition_keeps_pool_ownership(self):
        cancelled = qwen_window.register(4096, serve.MODEL)
        self.release_start.set()
        self.assertEqual(await self.pool._start_engine(self.engine), "loaded")
        self.engine.stop.assert_not_awaited()
        self.assertFalse(cancelled.is_set())

    async def test_cancel_after_submission_stops_before_original_walk(self):
        cancelled = qwen_window.register(4096, serve.MODEL)
        self.mx.eval.side_effect = lambda *group: cancelled.set()
        original = self.loader.materialize_lazy_state
        staged.register(dict(self.plan, chunk_bytes=64), cancelled=cancelled)
        with self.assertRaisesRegex(RuntimeError, "cancelled"):
            self.loader.materialize_lazy_state(self.model)
        self.mx.eval.assert_called_once()
        original.assert_not_called()
        self.assertNotIn("Q4_STAGED", self.log.getvalue())

    async def test_rejected_refresh_and_upstream_errors_emit_no_success(self):
        original = self.loader.materialize_lazy_state
        refresh = Mock(side_effect=[RuntimeError("deferred"), self.plan])
        staged.register(self.plan, refresh=refresh)
        with self.assertRaisesRegex(RuntimeError, "deferred"):
            self.loader.materialize_lazy_state(self.model)
        self.mx.eval.assert_not_called()
        original.side_effect = RuntimeError("buffer failure")
        with self.assertRaisesRegex(RuntimeError, "buffer failure"):
            self.loader.materialize_lazy_state(self.model)
        self.assertNotIn("Q4_STAGED", self.log.getvalue())

    async def test_changed_runtime_rejected_before_hooks(self):
        fake = NS(__version__="0.8.8", __file__=__file__)
        with patch.dict(sys.modules, {"omlx": fake}):
            with self.assertRaisesRegex(ValueError, "0.8.7"):
                qwen_window.verify_release()
            fake.__version__ = "0.8.7"
            with patch.object(Path, "read_bytes", return_value=b"modified"), \
                    self.assertRaisesRegex(ValueError, "unexpected oMLX"):
                qwen_window.verify_release()


class Lifecycle(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.object(replay.os, "getpgrp", create=True, return_value=42))
        self.enterContext(patch.object(replay.signal, "SIGKILL", create=True, new=9))

    def test_reused_group_leader_pid_is_never_signalled(self):
        server = Mock(pid=1234, returncode=0)
        server.poll.return_value = 0
        with patch.object(replay.os, "getpgid", create=True, return_value=server.pid), \
                patch.object(replay.os, "killpg", create=True) as kill:
            replay.stop_worker(server)
        kill.assert_not_called()

    def test_client_stop_error_does_not_skip_other_cleanup(self):
        server, client, watch, sandbox = Mock(), Mock(), Mock(), Mock()
        watch.wait.return_value = 42
        meta = dict(status="failed")
        with patch.object(replay, "stop", side_effect=OSError("client")), \
                patch.object(replay, "stop_worker") as stop_worker, self.assertRaises(OSError):
            replay.cleanup_worker(server, client, watch, sandbox, meta)
        stop_worker.assert_called_once_with(server)
        self.assertEqual(meta, dict(status="critical", watch_exit=42))
        sandbox.cleanup.assert_called_once()

    def test_stuck_watchdog_is_reaped_and_does_not_mask_critical_exit(self):
        for code, expected in [(-9, "no guard"), (42, "critical")]:
            watch = Mock(returncode=code)
            watch.poll.return_value = None
            expired = replay.sp.TimeoutExpired("watch", 10)
            watch.wait.side_effect = [expired, expired, code]
            meta = dict(status="ok")
            replay.finish_watch(watch, meta)
            self.assertEqual(meta["status"], expected)
            watch.kill.assert_called_once()
            self.assertEqual(watch.wait.call_count, 3)

    def test_cancelled_replay_reaps_client_group_watch_and_temporary_profile(self):
        server, watch, client = Mock(pid=1234), Mock(pid=1235), Mock(pid=1236)
        server.poll.return_value = watch.poll.return_value = client.poll.return_value = None
        watch.wait.return_value = 0
        client.poll.side_effect = [KeyboardInterrupt(), None]
        snapshot = dict(time="now", pressure=1, disk_free=16 << 30)
        with tempfile.TemporaryDirectory() as tmp, patch.object(replay, "LAB", Path(tmp)), \
                patch.object(replay, "state", return_value=snapshot), patch.object(replay.time, "sleep"), \
                patch.object(replay.sp, "Popen", side_effect=[server, watch, client]) as spawn, \
                patch.object(replay.socket, "socket") as sock, patch.object(replay.os, "killpg", create=True) as kill, \
                patch.object(replay.os, "getpgid", create=True, side_effect=ProcessLookupError), \
                patch.object(replay.http.client, "HTTPConnection") as http, redirect_stdout(io.StringIO()):
            sock.return_value.__enter__.return_value.getsockname.return_value = ("localhost", 1234)
            http.return_value.getresponse.return_value.status = 200
            with self.assertRaises(KeyboardInterrupt):
                replay.run("mxq-auto:q53:cancel")
            server_options = spawn.call_args_list[0].kwargs
            self.assertTrue(server_options["start_new_session"])
            self.assertFalse(Path(server_options["env"]["TMPDIR"]).exists())
            client.terminate.assert_called_once()
            kill.assert_any_call(server.pid, signal.SIGTERM)
            watch.wait.assert_called_once_with(timeout=10)
            meta = json.loads((Path(tmp) / "q-runs/mxq-auto-q53-cancel/meta.json").read_text())
            self.assertEqual(meta["status"], "cancelled")


if __name__ == "__main__":
    unittest.main()
