//! Short interface sounds made with Web Audio (no audio files): a soft tick for moving, a two-note chime for
//! selecting, a lower note for going back.

use std::cell::{Cell, RefCell};
use web_sys::{AudioContext, AudioContextState, OscillatorType};

thread_local! {
  static LAST_MOVE: Cell<f64> = const { Cell::new(-1.0) };
  static CONTEXT: RefCell<Option<AudioContext>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
pub enum Cue {
  Move,
  Select,
  Back,
}

/// Plays a cue. Browsers start audio only after a key press, which is always the case here.
pub fn play(cue: Cue) {
  CONTEXT.with(|slot| {
    let mut slot = slot.borrow_mut();
    if slot.is_none() {
      *slot = AudioContext::new().ok();
    }
    let Some(context) = slot.as_ref() else { return };
    // Holding an arrow key repeats fast; one tick per 80 ms is enough and spares the TV a pile of audio nodes.
    if matches!(cue, Cue::Move) {
      let now = context.current_time();
      if now - LAST_MOVE.get() < 0.08 {
        return;
      }
      LAST_MOVE.set(now);
    }
    if context.state() == AudioContextState::Suspended {
      let _ = context.resume();
    }
    // (frequency Hz, start offset s, length s, peak volume)
    let notes: &[(f32, f64, f64, f32)] = match cue {
      Cue::Move => &[(1180.0, 0.0, 0.05, 0.05)],
      Cue::Select => &[(660.0, 0.0, 0.09, 0.09), (990.0, 0.07, 0.14, 0.09)],
      Cue::Back => &[(520.0, 0.0, 0.09, 0.07), (390.0, 0.07, 0.12, 0.07)],
    };
    for (frequency, offset, length, volume) in notes {
      let _ = note(context, *frequency, *offset, *length, *volume);
    }
  });
}

fn note(context: &AudioContext, frequency: f32, offset: f64, length: f64, volume: f32) -> Result<(), wasm_bindgen::JsValue> {
  let oscillator = context.create_oscillator()?;
  let gain = context.create_gain()?;
  oscillator.set_type(OscillatorType::Sine);
  oscillator.frequency().set_value(frequency);
  let start = context.current_time() + offset;
  // A quick fade in and an exponential fade out, so it never clicks.
  gain.gain().set_value_at_time(0.0001, start)?;
  gain.gain().linear_ramp_to_value_at_time(volume, start + 0.008)?;
  gain.gain().exponential_ramp_to_value_at_time(0.0001, start + length)?;
  oscillator.connect_with_audio_node(&gain)?;
  gain.connect_with_audio_node(&context.destination())?;
  oscillator.start_with_when(start)?;
  oscillator.stop_with_when(start + length + 0.02)?;
  Ok(())
}
