#!/usr/bin/env python3
# Copyright (c) 2025 vivo Mobile Communication Co., Ltd.
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#       http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
"""Tests for kmiri_rustc.py: python3 build/scripts/kmiri/kmiri_rustc_test.py"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kmiri_rustc import native_debug_assertions  # noqa: E402

# Flags of build_config.gni's build types, followed by what blueos.gni's
# Miri mode appends.
DEBUG = ["-Copt-level=1", "-Cforce-frame-pointers=yes", "-Cdebug-assertions",
         "-Cdebuginfo=full"]
RELEASE = ["-Copt-level=z", "-Cstrip=debuginfo"]
MIRI = ["-Copt-level=0", "-Cdebuginfo=0"]


class NativeDebugAssertions(unittest.TestCase):

    def test_release_keeps_them_off(self):
        self.assertEqual(native_debug_assertions(RELEASE + MIRI),
                         "-Cdebug-assertions=off")

    def test_debug_sets_them_itself(self):
        self.assertIsNone(native_debug_assertions(DEBUG + MIRI))

    def test_separate_form(self):
        self.assertEqual(
            native_debug_assertions(["-C", "opt-level=s", "-C", "opt-level=0"]),
            "-Cdebug-assertions=off")
        self.assertIsNone(native_debug_assertions(
            ["-C", "opt-level=s", "-C", "debug-assertions=on",
             "-C", "opt-level=0"]))

    def test_native_level_zero(self):
        self.assertIsNone(
            native_debug_assertions(["-Copt-level=0", "-Copt-level=0"]))

    def test_no_native_level(self):
        self.assertIsNone(native_debug_assertions(MIRI))
        self.assertIsNone(native_debug_assertions([]))


if __name__ == "__main__":
    unittest.main()
