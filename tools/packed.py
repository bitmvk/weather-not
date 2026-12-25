def count(value, out):
    while value > 0b0111_1111:
        seven_low_bits = value & 0b0111_1111
        more_follow = 0b1000_0000
        out.append(seven_low_bits | more_follow)
        value >>= 7
    out.append(value)


def step(difference, out):
    is_negative = difference < 0
    count(-difference * 2 - 1 if is_negative else difference * 2, out)
