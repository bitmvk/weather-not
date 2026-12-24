"""Numbers in as few bytes as they need, as `src/packed.rs` reads them."""


def count(value, out):
    """Seven bits a byte, the lowest first. The top bit says that more follow."""
    while value > 127:
        out.append(value & 127 | 128)
        value >>= 7
    out.append(value)


def step(value, out):
    """A difference, which may be negative. The sign goes into the lowest bit."""
    count(value * 2 if value >= 0 else -value * 2 - 1, out)
