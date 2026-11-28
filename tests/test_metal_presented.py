"""Numerical regressions for the optional macOS presentation probe (stdlib only)."""
import math
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts'))
from native_metal_probe import summarize_presentations


class PresentedTests(unittest.TestCase):
    phase = {'region': 'fixture', 'phase_start_unix_ms': 1000,
             'phase_end_unix_ms': 2300}

    def points(self):
        return [dict(layer=1, callback_unix_ms=1100+i*1000/120,
                     presented_seconds=10+i/120, scene_revision=i+1)
                for i in range(121)]

    def summary(self, points):
        return summarize_presentations([self.phase], [points], trim_ms=0)[0]

    def test_new_scenes_at_120_hz_meet_the_target(self):
        result = self.summary(self.points())
        self.assertTrue(result['valid'])
        self.assertTrue(result['target_met'])
        self.assertAlmostEqual(result['presented_fps'], 120)
        self.assertAlmostEqual(result['scene_update_fps'], 120)

    def test_idle_resubmissions_do_not_count_as_new_scenes(self):
        points = self.points()
        for point in points:
            point['scene_revision'] = 1
        result = self.summary(points)
        self.assertAlmostEqual(result['presented_fps'], 120)
        self.assertEqual(result['scene_update_fps'], 0)
        self.assertFalse(result['target_met'])

    def test_two_60_hz_layers_do_not_become_120_hz(self):
        points = self.points()
        for index, point in enumerate(points):
            point['layer'] = 1 + index % 2
        result = self.summary(points)
        self.assertAlmostEqual(result['presented_fps'], 60)
        self.assertFalse(result['target_met'])

    def test_a_short_burst_followed_by_idle_does_not_pass(self):
        points = self.points()
        for point in points[61:]:
            point['scene_revision'] = 61
        result = self.summary(points)
        self.assertAlmostEqual(result['presented_fps'], 120)
        self.assertAlmostEqual(result['scene_update_fps'], 60)
        self.assertFalse(result['target_met'])

    def test_duplicate_callbacks_and_out_of_order_delivery_do_not_inflate_fps(self):
        points = self.points()
        result = self.summary(list(reversed(points + points)))
        self.assertEqual(result['presented_frames'], 121)
        self.assertEqual(result['duplicate_present_times'], 121)
        self.assertAlmostEqual(result['scene_update_fps'], 120)

    def test_a_dropped_drawable_fails_the_target(self):
        points = self.points()
        points.append(dict(points[60], presented_seconds=0))
        result = self.summary(points)
        self.assertEqual(result['zero_time_callbacks'], 1)
        self.assertFalse(result['target_met'])

    def test_a_long_gap_is_not_hidden_by_a_good_p95(self):
        points = self.points()
        del points[60]
        result = self.summary(points)
        self.assertAlmostEqual(result['interval_p95_ms'], 1000/120)
        self.assertGreater(result['max_interval_ms'], 16)
        self.assertEqual(result['missed_refresh_intervals'], 1)
        self.assertFalse(result['target_met'])

    def test_missing_or_short_samples_are_not_success(self):
        for points in [[], self.points()[:3]]:
            result = self.summary(points)
            self.assertFalse(result['valid'])
            self.assertFalse(result['target_met'])
            self.assertIsNone(result['presented_fps'])

    def test_nonfinite_or_negative_times_are_rejected(self):
        for invalid in [math.nan, math.inf, -1, True]:
            points = self.points()
            points[0]['presented_seconds'] = invalid
            with self.assertRaises(ValueError):
                self.summary(points)

    def test_reversed_phase_bounds_are_rejected(self):
        phase = dict(self.phase, phase_end_unix_ms=900)
        with self.assertRaises(ValueError):
            summarize_presentations([phase], [self.points()])


if __name__ == '__main__':
    unittest.main()
