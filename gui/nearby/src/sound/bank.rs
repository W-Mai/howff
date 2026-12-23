use super::Cue;
use mirui::audio::{AudioBank, AudioCue, AudioTone, CueId, NoteEvent, Score, Waveform};

// Each score is monophonic. Parallel parts have independent Mirui playheads.
const FLIP: [CueId; 1] = [CueId::new(40)];
const GRIP: [CueId; 2] = [CueId::new(41), CueId::new(42)];
const CLIP: [CueId; 3] = [CueId::new(43), CueId::new(44), CueId::new(45)];
const LIFT: [CueId; 2] = [CueId::new(46), CueId::new(47)];
const CONTACT: [CueId; 3] = [CueId::new(48), CueId::new(49), CueId::new(50)];
const LATCH: [CueId; 4] = [
    CueId::new(51),
    CueId::new(52),
    CueId::new(53),
    CueId::new(54),
];
const POWER: [CueId; 1] = [CueId::new(55)];
const UNLOCK: [CueId; 3] = [CueId::new(56), CueId::new(57), CueId::new(58)];
const POP: [CueId; 4] = [
    CueId::new(59),
    CueId::new(60),
    CueId::new(61),
    CueId::new(62),
];
const GLIDE: [CueId; 1] = [CueId::new(63)];
const RETURN: [CueId; 3] = [CueId::new(64), CueId::new(65), CueId::new(66)];
const UNCLIP: [CueId; 2] = [CueId::new(67), CueId::new(68)];

static CUES: &[AudioCue] = &[
    AudioCue::new(
        Cue::Focus.id(),
        Score::new(
            1000,
            29,
            false,
            &[
                NoteEvent::new(0, 11, 79, 29, Waveform::Square),
                NoteEvent::new(11, 17, 72, 32, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Confirm.id(),
        Score::new(
            1000,
            80,
            false,
            &[
                NoteEvent::new(0, 19, 72, 37, Waveform::Square),
                NoteEvent::new(19, 20, 79, 38, Waveform::Square),
                NoteEvent::new(39, 40, 84, 32, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Back.id(),
        Score::new(
            1000,
            71,
            false,
            &[
                NoteEvent::new(0, 20, 76, 29, Waveform::Square),
                NoteEvent::new(20, 23, 67, 31, Waveform::Square),
                NoteEvent::new(43, 27, 60, 40, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Refresh.id(),
        Score::new(
            1000,
            80,
            false,
            &[
                NoteEvent::new(0, 15, 60, 36, Waveform::Triangle),
                NoteEvent::new(15, 15, 72, 29, Waveform::Square),
                NoteEvent::new(30, 15, 79, 30, Waveform::Square),
                NoteEvent::new(45, 14, 84, 27, Waveform::Square),
                NoteEvent::new(59, 20, 79, 22, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::RoomFound.id(),
        Score::new(
            1000,
            160,
            false,
            &[
                NoteEvent::new(0, 28, 79, 27, Waveform::Square),
                NoteEvent::new(28, 45, 86, 28, Waveform::Square),
                NoteEvent::new(90, 23, 83, 22, Waveform::Square),
                NoteEvent::new(113, 46, 91, 21, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::JoinRequest.id(),
        Score::new(
            1000,
            198,
            false,
            &[
                NoteEvent::new(0, 21, 72, 30, Waveform::Square),
                NoteEvent::new(21, 42, 79, 26, Waveform::Square),
                NoteEvent::new(131, 21, 72, 28, Waveform::Square),
                NoteEvent::new(152, 45, 84, 28, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Ready.id(),
        Score::new(
            1000,
            247,
            false,
            &[
                NoteEvent::new(0, 28, 72, 32, Waveform::Square),
                NoteEvent::new(28, 26, 76, 32, Waveform::Square),
                NoteEvent::new(54, 30, 79, 32, Waveform::Square),
                NoteEvent::new(84, 31, 84, 32, Waveform::Square),
                NoteEvent::new(141, 74, 88, 32, Waveform::Square),
                NoteEvent::new(215, 31, 88, 13, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::RelaySend.id(),
        Score::new(
            1000,
            58,
            false,
            &[
                NoteEvent::new(0, 14, 67, 30, Waveform::Square),
                NoteEvent::new(14, 15, 74, 30, Waveform::Square),
                NoteEvent::new(29, 28, 79, 26, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Error.id(),
        Score::new(
            1000,
            109,
            false,
            &[
                NoteEvent::new(0, 32, 55, 31, Waveform::Square),
                NoteEvent::new(47, 38, 54, 28, Waveform::Square),
                NoteEvent::new(85, 23, 48, 32, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Restored.id(),
        Score::new(
            1000,
            125,
            false,
            &[
                NoteEvent::new(0, 24, 84, 27, Waveform::Square),
                NoteEvent::new(24, 23, 79, 30, Waveform::Square),
                NoteEvent::new(47, 26, 76, 28, Waveform::Square),
                NoteEvent::new(73, 51, 72, 30, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::RoomOpened.id(),
        Score::new(
            1000,
            104,
            false,
            &[
                NoteEvent::new(0, 28, 60, 31, Waveform::Square),
                NoteEvent::new(28, 27, 67, 31, Waveform::Square),
                NoteEvent::new(55, 48, 72, 29, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::PeerLost.id(),
        Score::new(
            1000,
            115,
            false,
            &[
                NoteEvent::new(0, 32, 74, 27, Waveform::Square),
                NoteEvent::new(43, 31, 67, 27, Waveform::Square),
                NoteEvent::new(74, 40, 55, 44, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::LabelOn.id(),
        Score::new(
            1000,
            133,
            false,
            &[
                NoteEvent::new(0, 39, 83, 29, Waveform::Square),
                NoteEvent::new(45, 61, 88, 28, Waveform::Square),
                NoteEvent::new(106, 26, 88, 13, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::LabelOff.id(),
        Score::new(
            1000,
            76,
            false,
            &[
                NoteEvent::new(0, 18, 88, 22, Waveform::Square),
                NoteEvent::new(18, 22, 79, 28, Waveform::Square),
                NoteEvent::new(40, 35, 64, 44, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::RelayCatch.id(),
        Score::new(
            1000,
            61,
            false,
            &[
                NoteEvent::new(0, 15, 79, 27, Waveform::Square),
                NoteEvent::new(15, 15, 74, 30, Waveform::Square),
                NoteEvent::new(30, 30, 72, 30, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Lock.id(),
        Score::new(
            1000,
            86,
            false,
            &[
                NoteEvent::new(0, 14, 72, 31, Waveform::Square),
                NoteEvent::new(14, 18, 67, 32, Waveform::Square),
                NoteEvent::new(32, 21, 60, 28, Waveform::Square),
                NoteEvent::new(53, 32, 48, 46, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::UnlockTap1.id(),
        Score::new(
            1000,
            36,
            false,
            &[
                NoteEvent::new(0, 18, 67, 26, Waveform::Square),
                NoteEvent::new(18, 17, 55, 37, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::UnlockTap2.id(),
        Score::new(
            1000,
            36,
            false,
            &[
                NoteEvent::new(0, 18, 72, 27, Waveform::Square),
                NoteEvent::new(18, 17, 60, 37, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::UnlockTap3.id(),
        Score::new(
            1000,
            40,
            false,
            &[
                NoteEvent::new(0, 20, 76, 28, Waveform::Square),
                NoteEvent::new(20, 19, 64, 38, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Unlock.id(),
        Score::new(
            1000,
            111,
            false,
            &[
                NoteEvent::new(0, 26, 79, 30, Waveform::Square),
                NoteEvent::new(26, 28, 84, 28, Waveform::Square),
                NoteEvent::new(54, 56, 88, 28, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::DockContact.id(),
        Score::new(
            1000,
            7,
            false,
            &[NoteEvent::new(0, 6, 0, 37, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockLatch.id(),
        Score::new(
            1000,
            80,
            false,
            &[
                NoteEvent::new(0, 9, 0, 55, Waveform::Noise),
                NoteEvent::new(72, 7, 0, 56, Waveform::Noise),
            ],
        ),
    ),
    AudioCue::new(
        Cue::DockPower.id(),
        Score::new(
            1000,
            300,
            false,
            &[
                NoteEvent::new(89, 47, 79, 12, Waveform::Square),
                NoteEvent::new(155, 144, 84, 10, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::DockUnlock.id(),
        Score::new(
            1000,
            7,
            false,
            &[NoteEvent::new(0, 6, 0, 50, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockPop.id(),
        Score::new(
            1000,
            10,
            false,
            &[NoteEvent::new(0, 9, 0, 46, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockReturn.id(),
        Score::new(
            1000,
            8,
            false,
            &[NoteEvent::new(0, 7, 0, 35, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockClip.id(),
        Score::new(
            1000,
            8,
            false,
            &[NoteEvent::new(0, 7, 0, 53, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockGrip.id(),
        Score::new(
            1000,
            6,
            false,
            &[NoteEvent::new(0, 5, 0, 54, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockLift.id(),
        Score::new(
            1000,
            6,
            false,
            &[NoteEvent::new(0, 5, 0, 26, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockGlide.id(),
        Score::new(
            1000,
            6,
            false,
            &[NoteEvent::new(0, 5, 0, 9, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockUnclip.id(),
        Score::new(
            1000,
            6,
            false,
            &[NoteEvent::new(0, 5, 0, 33, Waveform::Noise)],
        ),
    ),
    AudioCue::new(
        Cue::DockFlip.id(),
        Score::new(
            1000,
            13,
            false,
            &[NoteEvent::new(0, 12, 79, 23, Waveform::Square)],
        ),
    ),
    AudioCue::new(
        Cue::Page.id(),
        Score::new(
            1000,
            66,
            false,
            &[
                NoteEvent::new(0, 13, 67, 25, Waveform::Square),
                NoteEvent::new(13, 13, 74, 32, Waveform::Square),
                NoteEvent::new(26, 16, 79, 26, Waveform::Square),
                NoteEvent::new(42, 23, 84, 23, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Key.id(),
        Score::new(
            1000,
            21,
            false,
            &[
                NoteEvent::new(0, 10, 84, 20, Waveform::Square),
                NoteEvent::new(10, 10, 79, 27, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Toggle.id(),
        Score::new(
            1000,
            38,
            false,
            &[
                NoteEvent::new(0, 14, 67, 27, Waveform::Square),
                NoteEvent::new(14, 23, 76, 33, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Pause.id(),
        Score::new(
            1000,
            96,
            false,
            &[
                NoteEvent::new(0, 36, 79, 31, Waveform::Square),
                NoteEvent::new(59, 36, 79, 25, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Resume.id(),
        Score::new(
            1000,
            70,
            false,
            &[
                NoteEvent::new(0, 19, 72, 26, Waveform::Square),
                NoteEvent::new(19, 19, 76, 28, Waveform::Square),
                NoteEvent::new(38, 31, 79, 31, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Save.id(),
        Score::new(
            1000,
            132,
            false,
            &[
                NoteEvent::new(0, 18, 72, 34, Waveform::Square),
                NoteEvent::new(18, 19, 76, 30, Waveform::Square),
                NoteEvent::new(37, 20, 79, 30, Waveform::Square),
                NoteEvent::new(72, 59, 84, 33, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Load.id(),
        Score::new(
            1000,
            105,
            false,
            &[
                NoteEvent::new(0, 20, 79, 29, Waveform::Square),
                NoteEvent::new(20, 22, 72, 32, Waveform::Square),
                NoteEvent::new(42, 21, 76, 28, Waveform::Square),
                NoteEvent::new(63, 41, 84, 29, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        Cue::Charge.id(),
        Score::new(
            1000,
            94,
            false,
            &[
                NoteEvent::new(0, 16, 60, 38, Waveform::Triangle),
                NoteEvent::new(16, 19, 72, 25, Waveform::Square),
                NoteEvent::new(35, 20, 79, 28, Waveform::Square),
                NoteEvent::new(55, 38, 84, 24, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        FLIP[0],
        Score::new(
            1000,
            20,
            false,
            &[NoteEvent::new(0, 19, 67, 25, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        GRIP[0],
        Score::new(
            1000,
            4,
            false,
            &[NoteEvent::new(0, 3, 103, 43, Waveform::Square)],
        ),
    ),
    AudioCue::new(
        GRIP[1],
        Score::new(
            1000,
            9,
            false,
            &[NoteEvent::new(1, 7, 86, 25, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        CLIP[0],
        Score::new(
            1000,
            6,
            false,
            &[NoteEvent::new(0, 5, 100, 35, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        CLIP[1],
        Score::new(
            1000,
            11,
            false,
            &[NoteEvent::new(1, 9, 85, 23, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        CLIP[2],
        Score::new(
            1000,
            4,
            false,
            &[NoteEvent::new(0, 3, 110, 40, Waveform::Square)],
        ),
    ),
    AudioCue::new(
        LIFT[0],
        Score::new(
            1000,
            6,
            false,
            &[NoteEvent::new(0, 5, 104, 14, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        LIFT[1],
        Score::new(
            1000,
            8,
            false,
            &[NoteEvent::new(0, 7, 89, 9, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        CONTACT[0],
        Score::new(
            1000,
            9,
            false,
            &[NoteEvent::new(1, 7, 93, 18, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        CONTACT[1],
        Score::new(
            1000,
            11,
            false,
            &[NoteEvent::new(1, 9, 80, 18, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        CONTACT[2],
        Score::new(
            1000,
            4,
            false,
            &[NoteEvent::new(0, 3, 106, 22, Waveform::Square)],
        ),
    ),
    AudioCue::new(
        LATCH[0],
        Score::new(
            1000,
            77,
            false,
            &[
                NoteEvent::new(0, 4, 98, 39, Waveform::Square),
                NoteEvent::new(72, 4, 106, 40, Waveform::Square),
            ],
        ),
    ),
    AudioCue::new(
        LATCH[1],
        Score::new(
            1000,
            80,
            false,
            &[
                NoteEvent::new(0, 8, 87, 23, Waveform::Triangle),
                NoteEvent::new(73, 6, 99, 25, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        LATCH[2],
        Score::new(
            1000,
            82,
            false,
            &[
                NoteEvent::new(1, 11, 76, 29, Waveform::Triangle),
                NoteEvent::new(73, 8, 89, 20, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        LATCH[3],
        Score::new(
            1000,
            14,
            false,
            &[NoteEvent::new(1, 12, 70, 26, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        POWER[0],
        Score::new(
            1000,
            314,
            false,
            &[
                NoteEvent::new(89, 62, 67, 14, Waveform::Triangle),
                NoteEvent::new(155, 158, 72, 8, Waveform::Triangle),
            ],
        ),
    ),
    AudioCue::new(
        UNLOCK[0],
        Score::new(
            1000,
            5,
            false,
            &[NoteEvent::new(0, 4, 106, 35, Waveform::Square)],
        ),
    ),
    AudioCue::new(
        UNLOCK[1],
        Score::new(
            1000,
            8,
            false,
            &[NoteEvent::new(1, 6, 99, 20, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        UNLOCK[2],
        Score::new(
            1000,
            11,
            false,
            &[NoteEvent::new(1, 9, 89, 25, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        POP[0],
        Score::new(
            1000,
            5,
            false,
            &[NoteEvent::new(0, 4, 98, 37, Waveform::Square)],
        ),
    ),
    AudioCue::new(
        POP[1],
        Score::new(
            1000,
            11,
            false,
            &[NoteEvent::new(1, 9, 87, 26, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        POP[2],
        Score::new(
            1000,
            14,
            false,
            &[NoteEvent::new(1, 12, 76, 28, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        POP[3],
        Score::new(
            1000,
            14,
            false,
            &[NoteEvent::new(1, 12, 70, 22, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        GLIDE[0],
        Score::new(
            1000,
            6,
            false,
            &[NoteEvent::new(0, 5, 99, 5, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        RETURN[0],
        Score::new(
            1000,
            9,
            false,
            &[NoteEvent::new(0, 8, 87, 13, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        RETURN[1],
        Score::new(
            1000,
            13,
            false,
            &[NoteEvent::new(1, 11, 76, 20, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        RETURN[2],
        Score::new(
            1000,
            16,
            false,
            &[NoteEvent::new(1, 14, 70, 22, Waveform::Triangle)],
        ),
    ),
    AudioCue::new(
        UNCLIP[0],
        Score::new(
            1000,
            4,
            false,
            &[NoteEvent::new(0, 3, 110, 21, Waveform::Square)],
        ),
    ),
    AudioCue::new(
        UNCLIP[1],
        Score::new(
            1000,
            7,
            false,
            &[NoteEvent::new(0, 6, 102, 21, Waveform::Triangle)],
        ),
    ),
];
pub(super) static BANK: AudioBank = AudioBank::new(CUES);
pub(super) fn resonance(cue: Cue) -> &'static [AudioTone] {
    match cue {
        Cue::Focus => const { &[AudioTone::new(60, Waveform::Triangle, 30, 95)] },
        Cue::Confirm => {
            const {
                &[
                    AudioTone::new(60, Waveform::Triangle, 73, 156),
                    AudioTone::new(76, Waveform::Square, 48, 48).with_delay_ms(41),
                ]
            }
        }
        Cue::Back => const { &[AudioTone::new(55, Waveform::Triangle, 74, 144)] },
        Cue::Refresh => {
            const {
                &[
                    AudioTone::new(0, Waveform::Noise, 18, 70),
                    AudioTone::new(55, Waveform::Triangle, 73, 124),
                ]
            }
        }
        Cue::RoomFound => {
            const {
                &[
                    AudioTone::new(55, Waveform::Triangle, 83, 167),
                    AudioTone::new(67, Waveform::Triangle, 76, 104).with_delay_ms(90),
                ]
            }
        }
        Cue::JoinRequest => {
            const {
                &[
                    AudioTone::new(55, Waveform::Triangle, 79, 126),
                    AudioTone::new(60, Waveform::Triangle, 76, 136).with_delay_ms(131),
                ]
            }
        }
        Cue::Ready => {
            const {
                &[
                    AudioTone::new(48, Waveform::Triangle, 136, 196),
                    AudioTone::new(55, Waveform::Triangle, 119, 188).with_delay_ms(139),
                    AudioTone::new(79, Waveform::Square, 100, 90).with_delay_ms(141),
                ]
            }
        }
        Cue::RelaySend => const { &[AudioTone::new(55, Waveform::Triangle, 61, 137)] },
        Cue::Error => {
            const {
                &[
                    AudioTone::new(0, Waveform::Noise, 20, 99),
                    AudioTone::new(43, Waveform::Triangle, 77, 148).with_delay_ms(46),
                ]
            }
        }
        Cue::Restored => {
            const {
                &[
                    AudioTone::new(48, Waveform::Triangle, 129, 191),
                    AudioTone::new(60, Waveform::Triangle, 80, 98).with_delay_ms(75),
                ]
            }
        }
        Cue::RoomOpened => {
            const {
                &[
                    AudioTone::new(48, Waveform::Triangle, 113, 151),
                    AudioTone::new(64, Waveform::Square, 53, 68).with_delay_ms(54),
                ]
            }
        }
        Cue::PeerLost => const { &[AudioTone::new(50, Waveform::Triangle, 97, 154)] },
        Cue::LabelOn => {
            const {
                &[
                    AudioTone::new(64, Waveform::Triangle, 102, 140),
                    AudioTone::new(76, Waveform::Square, 75, 66).with_delay_ms(45),
                ]
            }
        }
        Cue::LabelOff => {
            const {
                &[
                    AudioTone::new(0, Waveform::Noise, 17, 49),
                    AudioTone::new(52, Waveform::Triangle, 62, 130).with_delay_ms(16),
                ]
            }
        }
        Cue::RelayCatch => const { &[AudioTone::new(60, Waveform::Triangle, 61, 147)] },
        Cue::Lock => {
            const {
                &[
                    AudioTone::new(0, Waveform::Noise, 14, 74).with_delay_ms(46),
                    AudioTone::new(43, Waveform::Triangle, 60, 148).with_delay_ms(38),
                ]
            }
        }
        Cue::UnlockTap1 => const { &[AudioTone::new(43, Waveform::Triangle, 41, 121)] },
        Cue::UnlockTap2 => const { &[AudioTone::new(48, Waveform::Triangle, 41, 128)] },
        Cue::UnlockTap3 => const { &[AudioTone::new(52, Waveform::Triangle, 46, 131)] },
        Cue::Unlock => {
            const {
                &[
                    AudioTone::new(60, Waveform::Triangle, 96, 146),
                    AudioTone::new(79, Waveform::Square, 87, 70).with_delay_ms(54),
                ]
            }
        }
        Cue::DockContact => const { &[AudioTone::new(98, Waveform::Triangle, 28, 45)] },
        Cue::DockLatch => {
            const {
                &[
                    AudioTone::new(93, Waveform::Triangle, 33, 81),
                    AudioTone::new(112, Waveform::Triangle, 39, 68).with_delay_ms(72),
                ]
            }
        }
        Cue::DockPower => {
            const {
                &[
                    AudioTone::new(55, Waveform::Triangle, 154, 91).with_delay_ms(89),
                    AudioTone::new(84, Waveform::Triangle, 365, 122).with_delay_ms(155),
                    AudioTone::new(72, Waveform::Sine, 348, 85).with_delay_ms(155),
                    AudioTone::new(84, Waveform::Sine, 245, 96).with_delay_ms(275),
                ]
            }
        }
        Cue::DockUnlock => const { &[AudioTone::new(112, Waveform::Triangle, 38, 58)] },
        Cue::DockPop => {
            const {
                &[
                    AudioTone::new(93, Waveform::Triangle, 34, 66),
                    AudioTone::new(0, Waveform::Noise, 30, 73),
                ]
            }
        }
        Cue::DockReturn => const { &[AudioTone::new(87, Waveform::Triangle, 28, 47)] },
        Cue::DockClip => const { &[AudioTone::new(100, Waveform::Triangle, 32, 50)] },
        Cue::DockGrip => const { &[] },
        Cue::DockLift => const { &[] },
        Cue::DockGlide => const { &[] },
        Cue::DockUnclip => const { &[] },
        Cue::DockFlip => const { &[] },
        Cue::Page => {
            const {
                &[
                    AudioTone::new(55, Waveform::Triangle, 66, 158),
                    AudioTone::new(0, Waveform::Noise, 13, 44),
                ]
            }
        }
        Cue::Key => const { &[AudioTone::new(67, Waveform::Triangle, 23, 83)] },
        Cue::Toggle => const { &[AudioTone::new(60, Waveform::Triangle, 37, 120)] },
        Cue::Pause => {
            const {
                &[
                    AudioTone::new(60, Waveform::Triangle, 115, 118),
                    AudioTone::new(72, Waveform::Square, 39, 58).with_delay_ms(57),
                ]
            }
        }
        Cue::Resume => const { &[AudioTone::new(60, Waveform::Triangle, 72, 139)] },
        Cue::Save => {
            const {
                &[
                    AudioTone::new(48, Waveform::Triangle, 128, 205),
                    AudioTone::new(76, Waveform::Square, 83, 88).with_delay_ms(72),
                ]
            }
        }
        Cue::Load => {
            const {
                &[
                    AudioTone::new(55, Waveform::Triangle, 104, 151),
                    AudioTone::new(60, Waveform::Triangle, 70, 106).with_delay_ms(61),
                ]
            }
        }
        Cue::Charge => const { &[AudioTone::new(48, Waveform::Triangle, 87, 141)] },
    }
}
pub(super) fn layers(cue: Cue) -> &'static [CueId] {
    match cue {
        Cue::DockFlip => &FLIP,
        Cue::DockGrip => &GRIP,
        Cue::DockClip => &CLIP,
        Cue::DockLift => &LIFT,
        Cue::DockContact => &CONTACT,
        Cue::DockLatch => &LATCH,
        Cue::DockPower => &POWER,
        Cue::DockUnlock => &UNLOCK,
        Cue::DockPop => &POP,
        Cue::DockGlide => &GLIDE,
        Cue::DockReturn => &RETURN,
        Cue::DockUnclip => &UNCLIP,
        _ => &[],
    }
}

pub(super) fn duration_ms(cue: Cue) -> u64 {
    std::iter::once(cue.id())
        .chain(layers(cue).iter().copied())
        .filter_map(|id| BANK.cue(id))
        .map(|part| {
            let score = &part.score;
            (u64::from(score.length_ticks) * 1000).div_ceil(u64::from(score.ticks_per_second))
        })
        .chain(
            resonance(cue)
                .iter()
                .map(|tone| u64::from(tone.delay_ms) + u64::from(tone.duration_ms)),
        )
        .max()
        .unwrap_or_default()
}
