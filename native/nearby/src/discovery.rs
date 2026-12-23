//! Presentation metadata carried by the group's WPS probe response.
use crate::catalog::{Index, IndexJob, portable_key};
use crate::context::Context;
use crate::session::{RoomEntry, State};
use crate::system::{command, read};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    pub owner: String,
    pub game: String,
    pub artwork: String,
}

// These WPS fields are plain config lines with a maximum of 32 UTF-8 bytes.
fn field(text: &str) -> String {
    let mut value = String::new();
    for c in text.chars() {
        if value.len() + c.len_utf8() > 32 {
            break;
        }
        value.push(if c.is_control() || matches!(c, '#' | '"') {
            ' '
        } else {
            c
        });
    }
    value.trim().to_owned()
}

pub(crate) fn host_fields(state: &State) -> String {
    let owner = crate::identity::local_name().unwrap_or_else(|| howff_menu::brand::NAME.into());
    let context = read::<Context>(&state.root().join("context.json")).ok();
    let game = context.as_ref().map_or(String::new(), |c| {
        if let Some((_, time)) = &c.room_checkpoint {
            format!("{time} {}", c.title)
        } else {
            c.title.clone()
        }
    });
    let key = context
        .as_ref()
        .and_then(|c| portable_key(&c.game_path, &crate::platform::content::roots().ok()?));
    format!(
        "device_name={}\nmanufacturer=Howff\nmodel_name={}\nmodel_number={}\nserial_number={}\n",
        field(&owner),
        field(if game.is_empty() { "Howff" } else { &game }),
        key.as_ref()
            .map(|key| crate::identity::encode(key))
            .as_deref()
            .unwrap_or("network"),
        state.room.token
    )
}

#[derive(Default)]
struct Advert {
    owner: String,
    game: String,
    key: String,
    room: String,
    manufacturer: String,
}

fn parse_wps(ies: &[u8]) -> Option<Advert> {
    let mut bytes = ies;
    let mut attributes = Vec::new();
    while !bytes.is_empty() {
        let header = bytes.get(..2)?;
        let end = 2 + usize::from(header[1]);
        let data = bytes.get(2..end)?;
        if header[0] == 221
            && let Some(wps) = data.strip_prefix(&[0, 0x50, 0xf2, 4])
        {
            attributes.extend_from_slice(wps);
        }
        bytes = &bytes[end..];
    }
    let mut data = attributes.as_slice();
    let mut ad = Advert::default();
    while !data.is_empty() {
        let header = data.get(..4)?;
        let end = 4 + usize::from(u16::from_be_bytes([header[2], header[3]]));
        let value = data.get(4..end)?;
        let target = match u16::from_be_bytes([header[0], header[1]]) {
            0x1011 => Some(&mut ad.owner),
            0x1021 => Some(&mut ad.manufacturer),
            0x1023 => Some(&mut ad.game),
            0x1024 => Some(&mut ad.key),
            0x1042 => Some(&mut ad.room),
            _ => None,
        };
        if let Some(target) = target {
            let value = std::str::from_utf8(value).ok()?.trim_end_matches('\0');
            if value.len() > 64 || value.chars().any(char::is_control) {
                return None;
            }
            *target = value.into();
        }
        data = &data[end..];
    }
    (ad.manufacturer == "Howff" && !ad.owner.is_empty()).then_some(ad)
}

fn advert(room: &RoomEntry, bss: &str) -> Option<Advert> {
    let value = |name: &str| bss.lines().find_map(|line| line.strip_prefix(name));
    if value("ssid=")? != room.ssid || !value("bssid=")?.eq_ignore_ascii_case(&room.bssid) {
        return None;
    }
    ["ie=", "beacon_ie="].into_iter().find_map(|field| {
        let hex = value(field)?;
        if hex.len() > 16384 || hex.len() % 2 != 0 {
            return None;
        }
        let ie = crate::identity::decode(hex, hex.len() / 2).ok()?;
        parse_wps(&ie).filter(|ad| ad.room == room.token)
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LocalGame {
    pub path: PathBuf,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
struct Preview {
    expires: f64,
    #[serde(default)]
    listing: Listing,
    local_game: Option<LocalGame>,
}

impl Preview {
    fn current(cache: &Value, room: &RoomEntry, now: f64) -> Option<Self> {
        let preview = Self::deserialize(&cache["listings"][&room.id]).ok()?;
        (now < preview.expires).then_some(preview)
    }

    fn display_listing(&self, room: &RoomEntry, current: Option<&Context>) -> Listing {
        let mut listing = self.listing.clone();
        if let Some(game) = &self.local_game {
            listing.game =
                crate::catalog::metadata::game_title(&game.path, &game.name, &listing.game);
        } else if let Some(game) =
            current.filter(|_| room.same_game_hint && listing.game.is_empty())
        {
            // A short SSID hint can decorate this view while waiting for WPS.
            // Never persist it as a local match or reuse it for another game.
            listing.game = game.title.clone();
            if let Some(image) = crate::catalog::cached_artwork(&game.game_path) {
                listing.artwork = image.to_string_lossy().into_owned();
            }
        }
        listing
    }
}

pub(crate) fn bind_preview(
    cache: &Value,
    room: &mut RoomEntry,
    now: f64,
    current: Option<&Context>,
) -> Option<LocalGame> {
    if room.purpose() != crate::purpose::SessionPurpose::Game {
        return None;
    }
    let preview = Preview::current(cache, room, now)?;
    room.listing = Some(preview.display_listing(room, current));
    preview.local_game
}

fn local_game<'a>(
    key: &str,
    index: &'a OnceLock<Option<Arc<Index>>>,
) -> Option<&'a crate::catalog::Entry> {
    let key = crate::identity::decode(key, 12).ok()?.try_into().ok()?;
    index
        .get_or_init(|| {
            let job = IndexJob::local().ok()?;
            Some(job.cached().unwrap_or_else(|| job.run()))
        })
        .as_ref()?
        .advertised_game(&key)
}

pub(crate) fn enrich(cache: &mut Value, rows: &mut Value, now: f64, current: Option<&Context>) {
    let Some(rows) = rows.as_array_mut() else {
        return;
    };
    let index = OnceLock::new();
    let mut next = serde_json::Map::new();
    for row in rows.iter_mut() {
        let Ok(room) = serde_json::from_value::<RoomEntry>(row.clone()) else {
            continue;
        };
        let record = Preview::current(cache, &room, now).unwrap_or_else(|| {
            let ad = command("wpa_cli", &["-i", "wlan0", "bss", &room.bssid], 2, true)
                .ok()
                .and_then(|bss| advert(&room, &bss));
            let mut hint = None;
            let mut listing = Listing::default();
            let ttl = if let Some(ad) = ad {
                listing.owner = ad.owner;
                if room.purpose() == crate::purpose::SessionPurpose::Game {
                    listing.game = ad.game;
                    if let Some(entry) = local_game(&ad.key, &index) {
                        listing.artwork = entry
                            .image()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        hint = Some(LocalGame {
                            path: entry.path().into(),
                            name: entry.name().into(),
                        });
                    }
                }
                60.0
            } else {
                listing.owner = crate::identity::remembered_name(&room.bssid).unwrap_or_default();
                2.0
            };
            Preview {
                expires: now + ttl,
                listing,
                local_game: hint,
            }
        });
        row["listing"] = json!(record.display_listing(&room, current));
        next.insert(room.id, json!(record));
    }
    cache["listings"] = Value::Object(next);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn local_preview_requires_a_current_matching_game_room() {
        let mut room = RoomEntry::observed(
            "DIRECT-NP-012345-0123456789abc",
            "12:34:56:78:9a:bc",
            75,
            "",
        )
        .unwrap();
        let mut cache = json!({"listings":{room.id.clone():{
            "expires": 30.0,
            "local_game": {"path":"/roms/nes/game.nes","name":"Local title"}
        }}});
        assert_eq!(
            bind_preview(&cache, &mut room, 29.0, None).unwrap().path,
            Path::new("/roms/nes/game.nes")
        );
        assert!(bind_preview(&cache, &mut room, 30.0, None).is_none());
        let mut other = room.clone();
        other.id.push_str("-other");
        assert!(bind_preview(&cache, &mut other, 29.0, None).is_none());
        other = room.clone();
        other.ssid = "DIRECT-NW-0123456789abc".into();
        assert!(bind_preview(&cache, &mut other, 29.0, None).is_none());
        cache["listings"][&room.id]
            .as_object_mut()
            .unwrap()
            .remove("local_game");
        assert!(bind_preview(&cache, &mut room, 29.0, None).is_none());
    }

    #[test]
    fn scan_metadata_is_bound_to_the_observed_group() {
        let ssid = "DIRECT-NP-abcdef-1111111111111";
        let mac = "02:00:00:00:00:01";
        let room = RoomEntry::observed(ssid, mac, 80, "").unwrap();
        let mut attrs = Vec::from([0, 0x50, 0xf2, 4]);
        for (tag, value) in [
            (0x1011u16, "阿梅的掌机"),
            (0x1021, "Howff"),
            (0x1023, "坦克大战"),
            (0x1042, &room.token),
        ] {
            attrs.extend(tag.to_be_bytes());
            attrs.extend((value.len() as u16).to_be_bytes());
            attrs.extend(value.as_bytes());
        }
        let mut ie = vec![221, attrs.len() as u8];
        ie.extend(attrs);
        let bss = format!(
            "bssid={mac}\nssid={ssid}\nie={}",
            crate::identity::encode(&ie)
        );
        let ad = advert(&room, &bss).unwrap();
        assert_eq!(
            (ad.owner.as_str(), ad.game.as_str()),
            ("阿梅的掌机", "坦克大战")
        );
        assert!(advert(&room, &bss.replace(mac, "02:00:00:00:00:02")).is_none());
        assert!(advert(&room, &bss.replace("31313131", "32323232")).is_none());
        assert!(advert(&room, &bss[..bss.len() - 2]).is_none());
        assert_eq!(
            portable_key(Path::new("/roms/snes/a.zip"), &["/roms".into()]),
            portable_key(Path::new("/roms2/snes/a.zip"), &["/roms2".into()])
        );
    }
}
