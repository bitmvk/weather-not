import time

HOUR = 3600
DAY = 24 * HOUR
AHEAD = 5 * DAY
BEHIND = 7 * DAY
FORECAST_RUNS_EVERY = 6 * HOUR
FORECAST_STEPS_EVERY = 3 * HOUR


def rounded_down(seconds, unit):
    return seconds // unit * unit


def stamp(seconds, form):
    return time.strftime(form, time.gmtime(seconds))


def runs_back_from(now, reach):
    latest = rounded_down(now, FORECAST_RUNS_EVERY)
    return range(latest, latest - reach, -FORECAST_RUNS_EVERY)
