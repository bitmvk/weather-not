import unittest
from unittest import mock

from . import satellites
from .download import NotPublished


class NewestPictureOfASatellite(unittest.TestCase):
    def newest_of(self, keys):
        with mock.patch.object(satellites, "find_keys", return_value=keys):
            return satellites.newest_key("https://example.invalid", "clouds/")

    def test_an_hour_without_pictures_is_not_published(self):
        with self.assertRaises(NotPublished):
            self.newest_of([])

    def test_the_last_picture_is_the_newest(self):
        self.assertEqual(self.newest_of(["clouds/08", "clouds/09"]), "clouds/09")
