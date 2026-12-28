import io
import unittest
import urllib.error
from unittest import mock

from . import download
from .download import NotPublished, fetch, first_published

URL = "https://example.invalid/forecast"


def answering(code):
    def urlopen(request, timeout):
        raise urllib.error.HTTPError(request.full_url, code, "answer", {}, io.BytesIO())

    return urlopen


class ForecastsNotPublishedYet(unittest.TestCase):
    def test_a_missing_file_is_not_published_and_asked_for_once(self):
        for code in download.NOT_PUBLISHED:
            with mock.patch("urllib.request.urlopen", side_effect=answering(code)) as urlopen:
                with self.assertRaises(NotPublished):
                    fetch(URL)
            self.assertEqual(urlopen.call_count, 1)

    def test_a_failing_server_is_asked_again_and_then_fails(self):
        with (
            mock.patch("urllib.request.urlopen", side_effect=answering(500)) as urlopen,
            mock.patch("time.sleep"),
        ):
            with self.assertRaises(urllib.error.HTTPError) as failed:
                fetch(URL)
        self.assertNotIsInstance(failed.exception, NotPublished)
        self.assertEqual(urlopen.call_count, download.ATTEMPTS)

    def test_the_first_run_that_is_published_is_taken(self):
        def ask(run):
            if run > 2:
                raise NotPublished(run)
            return f"file of {run}"

        self.assertEqual(first_published([4, 3, 2, 1], ask), (2, "file of 2"))
        self.assertIsNone(first_published([4, 3], ask))

    def test_a_failing_server_is_not_taken_for_a_run_not_published_yet(self):
        def ask(run):
            raise urllib.error.HTTPError(URL, 500, "failing", {}, io.BytesIO())

        with self.assertRaises(urllib.error.HTTPError):
            first_published([2, 1], ask)


if __name__ == "__main__":
    unittest.main()
