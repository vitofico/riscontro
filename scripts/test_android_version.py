import unittest

from android_version import release_name


class ReleaseNameTest(unittest.TestCase):
    def test_numeric_sequence_and_reset(self):
        tags = ["v2026.12.24.99", "v2026.12.25.9", "v2026.12.25.12", "v2026.12.25.13-rc"]
        self.assertEqual(release_name("2026.12.25", tags, []), "2026.12.25.13")
        self.assertEqual(release_name("2026.12.26", tags, []), "2026.12.26.1")

    def test_retry_reuses_published_version(self):
        tags = ["v2026.12.25.22", "v2026.12.25.23"]
        self.assertEqual(release_name("2026.12.25", tags, tags[:1]), "2026.12.25.22")
        with self.assertRaises(ValueError):
            release_name("2026.12.25", tags, tags)
