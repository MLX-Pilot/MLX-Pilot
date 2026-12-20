"""Audit the effective Qwen4 prompt in the isolated HC3 lab process."""
import re


def audit(head, tail, opened, expected):
    match = re.match(r"<\|im_start\|>system\nReasoning effort is set to (high|off)\.", head)
    suffix = "<|im_start|>assistant\n<think>" + ("</think>" if expected == "off" else "")
    if (not match or match[1] != expected or not tail.endswith(suffix)
            or opened != (expected == "high")):
        raise ValueError("unexpected Qwen4 template or thinking state")


def register(expected):
    from omlx.engine.vlm import VLMBatchedEngine
    from omlx.api.thinking import ThinkingParser, prompt_opens_thinking

    process = VLMBatchedEngine._process_chat_messages

    def checked(self, messages, tools, kwargs):
        result = process(self, messages, tools, kwargs)
        ids = result[0]
        if not isinstance(ids, list) or not ids:
            raise ValueError("expected tokenized text-only prompts")
        tokenizer = self.tokenizer
        head = tokenizer.decode(ids[:32], skip_special_tokens=False)
        tail = tokenizer.decode(ids[-16:], skip_special_tokens=False)
        opened, _ = prompt_opens_thinking(tokenizer, tail, prompt_token_ids=ids)
        audit(head, tail, opened, expected)
        print("Q4_EFFORT", expected, len(ids), flush=True)
        return result

    VLMBatchedEngine._process_chat_messages = checked
    if expected == "high":
        finish = ThinkingParser.finish

        def only_final(self, *, truncated=False, has_tool_calls=False):
            # Never count the parser's recovery of an unclosed thought as a final answer.
            if (not truncated and not has_tool_calls and self._in_thinking and
                    not self._close_seen and not self._content_emitted and self._thinking_accumulated):
                print("Q4_RECOVERY_BLOCKED", flush=True)
                truncated = True
            return finish(self, truncated=truncated, has_tool_calls=has_tool_calls)

        ThinkingParser.finish = only_final
