//! Efeitos sonoros sintetizados em memória (não há arquivos de áudio).
use bevy::{audio::AudioSource, prelude::*};

use crate::common::{GameSet, Sfx};

const RATE: u32 = 22_050;

#[derive(Resource)]
struct Sounds(Vec<(Sfx, Handle<AudioSource>)>);

/// Tom que desliza de `from` para `to` Hz, misturado com ruído.
fn synth(from: f32, to: f32, seconds: f32, noise: f32) -> Vec<u8> {
    let count = (seconds * RATE as f32) as u32;
    let data_len = count * 2;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + data_len).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]); // PCM, mono
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(data_len.to_le_bytes());
    let (mut phase, mut seed) = (0.0f32, 0x1234_5678u32);
    for i in 0..count {
        let k = i as f32 / count as f32;
        phase += from.lerp(to, k) / RATE as f32;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let hiss = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let tone = (phase * std::f32::consts::TAU).sin();
        let envelope = (1.0 - k).powi(2) * (i as f32 / 100.0).min(1.0);
        let sample = (tone * (1.0 - noise) + hiss * noise) * envelope * 0.35;
        wav.extend(((sample * i16::MAX as f32) as i16).to_le_bytes());
    }
    wav
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, play.in_set(GameSet::Visual));
}

fn setup(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let sounds = [
        (Sfx::Swing, synth(500.0, 200.0, 0.08, 0.9)),
        (Sfx::Punch, synth(200.0, 70.0, 0.12, 0.35)),
        (Sfx::Kick, synth(140.0, 40.0, 0.25, 0.3)),
        (Sfx::Dash, synth(300.0, 900.0, 0.2, 0.7)),
        (Sfx::Slam, synth(90.0, 30.0, 0.5, 0.45)),
        (Sfx::Bolt, synth(1200.0, 400.0, 0.3, 0.1)),
        (Sfx::Hurt, synth(260.0, 120.0, 0.18, 0.2)),
        (Sfx::Death, synth(220.0, 45.0, 0.6, 0.2)),
        (Sfx::LevelUp, synth(400.0, 1200.0, 0.7, 0.0)),
        (Sfx::Potion, synth(600.0, 900.0, 0.25, 0.0)),
        (Sfx::Build, synth(180.0, 90.0, 0.15, 0.5)),
    ];
    let handles = sounds
        .into_iter()
        .map(|(sfx, bytes)| {
            (
                sfx,
                assets.add(AudioSource {
                    bytes: bytes.into(),
                }),
            )
        })
        .collect();
    commands.insert_resource(Sounds(handles));
}

fn play(mut commands: Commands, mut messages: MessageReader<Sfx>, sounds: Res<Sounds>) {
    for message in messages.read() {
        if let Some((_, handle)) = sounds.0.iter().find(|(sfx, _)| sfx == message) {
            commands.spawn((AudioPlayer(handle.clone()), PlaybackSettings::DESPAWN));
        }
    }
}
