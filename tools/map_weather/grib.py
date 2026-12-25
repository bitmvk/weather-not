import contextlib

import eccodes


@contextlib.contextmanager
def opened(message):
    handle = eccodes.codes_new_from_message(message)
    try:
        yield handle
    finally:
        eccodes.codes_release(handle)


def values_in_message_order(message):
    with opened(message) as handle:
        return eccodes.codes_get_values(handle)


def values_from_date_line_and_north_pole(message, shape):
    with opened(message) as handle:

        def read(key):
            return eccodes.codes_get(handle, key)

        found = read("Nj"), read("Ni")
        corner = read("latitudeOfFirstGridPointInDegrees"), read("longitudeOfFirstGridPointInDegrees") % 360
        if found != shape or corner != (90, 180):
            raise ValueError(f"the forecast has a new shape: {found} from {corner}")
        return eccodes.codes_get_values(handle).reshape(shape)
