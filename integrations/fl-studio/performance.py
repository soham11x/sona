
def createDialog():
    form = flp.ScriptDialog("Sona performance",
                            f"Set your project to {BPM} BPM, {METER}. "
                            "Append a channel to the current piano roll.")
    form.addInputCombo("Channel", list(CHANNELS), 0)
    return form


def apply(form):
    channel = list(CHANNELS)[form.getInputValue("Channel")]
    ticks_per_frame = flp.score.PPQ * BPM / (60 * RATE)
    for start, end, pitch, velocity in CHANNELS[channel]:
        note = flp.Note()
        note.number = pitch
        note.velocity = velocity
        note.time = round(start * ticks_per_frame)
        note.length = max(1, round(end * ticks_per_frame) - note.time)
        flp.score.addNote(note)
