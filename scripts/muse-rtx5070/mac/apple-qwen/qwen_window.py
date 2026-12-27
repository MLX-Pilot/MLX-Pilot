"""Request and load guards for the private, single-model Qwen4 worker."""
import asyncio
from contextlib import suppress
from contextvars import ContextVar
import hashlib
import json
from pathlib import Path
from threading import Event

# The lab installs an archive, so verify actual source bytes, not a Git checkout
# or just the release number. Keep in sync with the replay manifest.
REVISION = "70b48f6a02321430db2276d0fd7d0454724db2a0"
PINNED = {
    "utils/model_loading.py": "4e11537de505423119fb2c57a6b70c7598dd028a4167a7c47f8c203671719c8e",
    "patches/moe_expert_offload.py": "717703814ea13e667240dae9b33c605d0145fa994e3188dfbe3468de4e442c0e",
    "engine/vlm.py": "8c08109af6003744d357235feef2efe91965c94becbd0284cd07d15817026661",
    "engine_pool.py": "dfcee01329b584c5fd47f4e35b977fd7bf13aa69bef6c69e4c8d643bc57f8689",
    "scheduler.py": "4bb2a3c3f6a60bb30b2d9aa18f7db9417e5a846fd599f42ec713ea2971cb0865",
    "server.py": "0161fd1a221cc0f7e95ed676fd4fbfaca2189c9f30261ee83c88305562e0fd6b",
    "engine_core.py": "83d802068b7bfeb65d744324423551705dfde2c90b9467053e5cf87b53ee1d88",
    "model_discovery.py": "5867b96d6730c7322919df352f0005b01fee38283b612867999c4e98441bc8d2",
    "api/thinking.py": "5a7635a3a84cfb58cbefe8e2c42dc4451f65c148512300895e769096914b915b",
}


def verify_release():
    import omlx
    if omlx.__version__ != "0.8.7":
        raise ValueError(f"expected oMLX 0.8.7 at {REVISION}")
    root = Path(omlx.__file__).parent
    for name, digest in PINNED.items():
        if hashlib.sha256((root / name).read_bytes()).hexdigest() != digest:
            raise ValueError(f"unexpected oMLX {name}, expected revision {REVISION}")


def register(context, model_id, kv_bits=16):
    """Install once, before the private CLI starts. Never patch a shared server."""
    from omlx.engine.vlm import VLMBatchedEngine as Engine
    from omlx.engine_pool import EnginePool
    from omlx.exceptions import InvalidRequestError
    from omlx.scheduler import Scheduler

    acquire = EnginePool._start_engine
    start = Engine.start
    preflight = Engine.preflight_chat
    estimate = Engine._preflight_or_raise_with_eviction
    resolve = Scheduler._resolve_generation_prompt_start
    cancelled = Event()
    response_limit = ContextVar("qwen4_response_limit", default=None)

    def check(prompt, output):
        from omlx.server import get_max_context_window

        if cancelled.is_set():
            raise RuntimeError("restart the worker after a failed Qwen4 load")
        # max_tokens caps all generated IDs, including any reasoning. The
        # optional thinking_budget can only constrain a subset of those IDs.
        effective = get_max_context_window(model_id)
        if any(type(n) is not int or n <= 0 for n in (prompt, output, context, effective)):
            raise InvalidRequestError("Invalid Qwen4 token budget", field="max_tokens")
        window = min(context, effective)
        if prompt + output > window:
            raise InvalidRequestError(
                f"Qwen4 needs {prompt} prompt + {output} output tokens (including reasoning), "
                f"exceeding the {window}-token window", field="max_tokens")
        return window

    async def guarded_acquire(engine):
        # oMLX shields Engine.start and drains it before stopping the engine.
        # Signal the loader immediately, then let that cleanup finish intact.
        task = asyncio.create_task(acquire(engine))
        try:
            return await asyncio.shield(task)
        except asyncio.CancelledError:
            cancelled.set()
            if not task.cancel() and not task.cancelled() and task.exception() is None:
                # Acquisition finished just before the caller was cancelled.
                # The pool never got to register this engine for cleanup.
                task = asyncio.create_task(engine.stop())
            while not task.done():
                with suppress(asyncio.CancelledError, Exception):
                    await asyncio.shield(task)
            with suppress(asyncio.CancelledError, Exception):
                task.result()
            raise

    async def guarded_start(self):
        if cancelled.is_set():
            raise RuntimeError("restart the worker after a failed Qwen4 load")
        try:
            return await start(self)
        except BaseException as error:
            # Cancelling the coroutine does not cancel work on the MLX executor.
            interrupted = cancelled.is_set()
            cancelled.set()
            print("Q4_LOAD_FAILED", type(error).__name__, flush=True)
            if interrupted and isinstance(error, Exception):
                # The executor stopped cooperatively. Preserve cancellation
                # across the pool's shield rather than reporting a failed task.
                raise asyncio.CancelledError from error
            raise

    async def chat(self, *args, **kwargs):
        # Preflight precedes SSE headers. Use oMLX's actual rendered length
        # without applying a second template or sharing state across requests.
        token = response_limit.set(kwargs.get("max_tokens"))
        try:
            return await preflight(self, *args, **kwargs)
        finally:
            response_limit.reset(token)

    async def early(self, scheduler, *, num_prompt_tokens, request_id):
        output = response_limit.get()
        if output is not None:
            check(num_prompt_tokens, output)
        return await estimate(self, scheduler, num_prompt_tokens=num_prompt_tokens,
                              request_id=request_id)

    def before_enqueue(self, request):
        # Scheduler.add_request calls this after final tokenization and before
        # prefix lookup or queue insertion, including direct completions.
        prompt = len(request.prompt_token_ids)
        output = request.sampling_params.max_tokens
        window = check(prompt, output)
        # VLM startup can disable a configured cache on an upstream error.
        # The requested profile alone does not establish the effective KV.
        if (self._turboquant_kv_bits != (None if kv_bits == 16 else kv_bits)
                or kv_bits != 16 and (self._turboquant_kv_scheme != f"affine{kv_bits}"
                                      or self._turboquant_skip_last is not True)):
            cancelled.set()
            raise RuntimeError("effective oMLX KV differs from admitted plan")
        result = resolve(self, request)
        print("Q4_CONTEXT", json.dumps(dict(prompt_tokens=prompt, max_tokens=output,
                                            context=window)), flush=True)
        return result

    EnginePool._start_engine = staticmethod(guarded_acquire)
    Engine.start = guarded_start
    Engine.preflight_chat = chat
    Engine._preflight_or_raise_with_eviction = early
    Scheduler._resolve_generation_prompt_start = before_enqueue
    return cancelled
