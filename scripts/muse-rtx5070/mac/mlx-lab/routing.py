"""Exact Muse recipient handling, independent of the backend and the network."""

EOS = (200001, 200008)


class Messages:
    """Only user-addressed text may leave the process.

    The opener ends in '<|start|>assistant'. Markers are tokenizer IDs,
    so ordinary substrings inside the body cannot accidentally change state.
    """

    def __init__(self, tokenizer):
        from tokenizers.decoders import DecodeStream

        self.tok = tokenizer
        self.decode_stream = DecodeStream
        self.decoder = self.decode_stream()
        self.start = tokenizer.token_to_id("<|start|>")
        self.message = tokenizer.token_to_id("<|message|>")
        self.eom = tokenizer.token_to_id("<|eom|>")
        if None in (self.start, self.message, self.eom):
            raise ValueError("Missing Muse control IDs")
        self.header = "assistant"
        self.route = "header"
        self.reasoning_tokens = 0
        self.visible_tokens = 0

    def push(self, token):
        if token in EOS:
            return {}
        if token == self.start:
            if self.route != "next":
                raise ValueError("Unexpected assistant start")
            self.route = "header"
            self.decoder = self.decode_stream()
            self.header = ""
            return {}
        if token == self.eom:
            if self.route not in ("reasoning_content", "content"):
                raise ValueError("Unexpected end of message")
            self.route = "next"
            return {}
        if token == self.message:
            if self.route != "header":
                raise ValueError("Unexpected message delimiter")
            self.decoder = self.decode_stream()
            if self.header == "assistant to=self":
                self.route = "reasoning_content"
            elif self.header in ("assistant to=user", "assistant"):
                self.route = "content"
            else:
                raise ValueError("Unexpected recipient")
            return {}
        piece = self.decoder.step(self.tok, token) or ""
        if self.route == "header":
            self.header += piece
            if len(self.header) > 40:
                raise ValueError("Invalid recipient")
            return {}
        if self.route == "reasoning_content":
            self.reasoning_tokens += 1
            # compare-muse records time and character count only.
            return {"reasoning_content": "*" * len(piece)} if piece else {}
        if self.route != "content":
            raise ValueError("Text outside a message")
        self.visible_tokens += 1
        return {"content": piece} if piece else {}


def proposal(history, limit, minimum=2, maximum=6):
    """Most recent match of the longest repeated suffix in this request."""
    if limit < 1 or len(history) <= minimum:
        return []
    for size in range(min(maximum, len(history) - 1), minimum - 1, -1):
        suffix = history[-size:]
        for pos in range(len(history) - size - 1, -1, -1):
            if history[pos:pos + size] == suffix:
                start = pos + size
                return history[start:start + limit]
    return []


def verified(proposed, winners):
    """Always include the teacher's own next token, even on full acceptance."""
    if len(winners) != len(proposed) + 1:
        raise ValueError("Verification must score one extra position")
    accepted = 0
    for guess, actual in zip(proposed, winners):
        if guess != actual or actual in EOS:
            break
        accepted += 1
    return winners[:accepted + 1], accepted
