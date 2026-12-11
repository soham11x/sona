"""Verify the exported groove.sona script against the documented FL host API.

Usage: python tests/fl_handoff.py "path/to/Sona Performance.pyscript"
"""

import runpy
import sys
from types import SimpleNamespace


class Dialog:
    def __init__(self, title, description):
        assert "112" in description and "4/4" in description

    def addInputCombo(self, name, channels, default):
        assert name == "Channel"
        self.channels = channels

    def getInputValue(self, name):
        return self.channels.index("keys")


for ppq in (96, 960):
    notes = [None]  # Import must leave pre-existing notes untouched.
    sys.modules["flpianoroll"] = SimpleNamespace(
        ScriptDialog=Dialog, Note=SimpleNamespace,
        score=SimpleNamespace(PPQ=ppq, addNote=notes.append),
    )
    script = runpy.run_path(sys.argv[1])
    script["apply"](script["createDialog"]())
    assert notes[0] is None and len(notes) == 13
    for bar in range(4):
        chord = notes[1 + 3 * bar:4 + 3 * bar]
        assert [note.number for note in chord] == ([60, 63, 67] if bar % 2 == 0 else [58, 62, 65])
        assert all(note.time == 4 * ppq * bar for note in chord)
        assert all(note.length == 3 * ppq and 0 < note.velocity <= 1 for note in chord)

print("FL piano roll handoff: two PPQs, four chords, existing notes preserved")
