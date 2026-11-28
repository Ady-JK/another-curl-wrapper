"""Bounded local payload generation used by both native large-response probes."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts'))
from native_json_fixture import chunks


class JsonFixtureTests(unittest.TestCase):
    def test_each_shape_is_exact_sized_valid_json_in_bounded_chunks(self):
        for shape in ['records', 'string', 'tiny', 'gzip']:
            for size in [1024, 65536, 65537, 1024*1024]:
                with self.subTest(shape=shape, size=size):
                    pieces = list(chunks(shape, size))
                    self.assertTrue(all(len(piece) <= 65536 for piece in pieces))
                    payload = b''.join(pieces)
                    self.assertEqual(len(payload), size)
                    value = json.loads(payload)
                    if shape == 'string':
                        self.assertTrue(value.endswith('TAIL_SENTINEL'))
                    elif shape == 'tiny':
                        self.assertTrue(all(item == 0 for item in value))
                    else:
                        self.assertTrue(value['padding'].endswith('TAIL_SENTINEL'))
                        self.assertEqual(value['rows'][0]['name'], 'local☕')


if __name__ == '__main__':
    unittest.main()
