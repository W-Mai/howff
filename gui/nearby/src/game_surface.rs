use std::fs::OpenOptions;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, Ordering};

use mirui::types::PhysicalRect;

const MAGIC: u32 = 0x314f5748;
const HEADER_SIZE: usize = 48;
const PIXEL_BYTES: usize = 4;
const MAX_DIMENSION: usize = 1280;

// This layout is shared with the GLES consumer in native/retroarch_overlay.
#[repr(C)]
struct Header {
    magic: AtomicU32,
    width: u32,
    height: u32,
    submitted: AtomicU32,
    consumed: AtomicU32,
    consumer: AtomicU32,
    visible: AtomicU32,
    rect: [u32; 4],
    presented: AtomicU32,
}

const _: () = assert!(std::mem::size_of::<Header>() == HEADER_SIZE);

pub(crate) struct GameSurface {
    mapping: NonNull<Header>,
    bytes: usize,
    size: [u16; 2],
    generation: u32,
    consumer: u32,
    damage: Option<PhysicalRect>,
}

impl GameSurface {
    pub fn create(path: &Path, width: u16, height: u16) -> io::Result<Self> {
        let size = [usize::from(width), usize::from(height)];
        if !size.iter().all(|side| (1..=MAX_DIMENSION).contains(side)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid overlay size",
            ));
        }
        let bytes = HEADER_SIZE + size[0] * size[1] * PIXEL_BYTES;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        file.set_len(bytes as u64)?;
        // The private file has one publisher and a consumer holding read access
        // to a submitted region until it acknowledges the generation.
        let map = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                bytes,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if map == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        let mapping = NonNull::new(map.cast::<Header>()).expect("mmap returned a valid address");
        unsafe {
            mapping.as_ptr().write(Header {
                magic: AtomicU32::new(0),
                width: u32::from(width),
                height: u32::from(height),
                submitted: AtomicU32::new(0),
                consumed: AtomicU32::new(0),
                consumer: AtomicU32::new(0),
                visible: AtomicU32::new(0),
                rect: [0; 4],
                presented: AtomicU32::new(0),
            });
            (*mapping.as_ptr()).magic.store(MAGIC, Ordering::Release);
        }
        let damage = Some(PhysicalRect::from_size(width, height));
        Ok(Self {
            mapping,
            bytes,
            size: [width, height],
            generation: 0,
            consumer: 0,
            damage,
        })
    }

    pub fn damage(&mut self, area: PhysicalRect) {
        if area.is_empty() {
            return;
        }
        self.damage = Some(self.damage.map_or(area, |previous| {
            let x = previous.x().min(area.x());
            let y = previous.y().min(area.y());
            let right = previous.right().max(area.right());
            let bottom = previous.bottom().max(area.bottom());
            PhysicalRect::new(x, y, right - x, bottom - y).expect("valid damage union")
        }));
    }

    pub fn publish(&mut self, rgba: &[u8]) {
        let pointer = self.mapping.as_ptr();
        let consumer = unsafe { (*pointer).consumer.load(Ordering::Acquire) };
        if consumer != self.consumer {
            self.consumer = consumer;
            self.damage = Some(PhysicalRect::from_size(self.size[0], self.size[1]));
        }
        if consumer == 0
            || unsafe { (*pointer).consumed.load(Ordering::Acquire) } != self.generation
        {
            return;
        }
        let Some(area) = self.damage.take() else {
            return;
        };
        let [width, height] = self.size;
        let screen = PhysicalRect::from_size(width, height);
        let Some(area) = area.intersection(screen) else {
            return;
        };
        let stride = usize::from(width) * PIXEL_BYTES;
        assert_eq!(rgba.len(), stride * usize::from(height));
        let x = usize::from(area.x()) * PIXEL_BYTES;
        let line = usize::from(area.width()) * PIXEL_BYTES;
        let y = usize::from(area.y());
        unsafe {
            let pixels = pointer.cast::<u8>().add(HEADER_SIZE);
            for row in y..usize::from(area.bottom()) {
                let offset = row * stride + x;
                std::ptr::copy_nonoverlapping(rgba.as_ptr().add(offset), pixels.add(offset), line);
            }
            (*pointer).rect = [area.x(), area.y(), area.width(), area.height()].map(u32::from);
            self.generation = self.generation.wrapping_add(1);
            if self.generation == 0 {
                self.generation = 1;
            }
            (*pointer)
                .submitted
                .store(self.generation, Ordering::Release);
        }
    }

    pub fn latest_was_presented(&self) -> bool {
        let header = unsafe { self.mapping.as_ref() };
        self.damage.is_none()
            && self.generation != 0
            && header.consumer.load(Ordering::Acquire) == self.consumer
            && header.presented.load(Ordering::Acquire) == self.generation
    }

    pub fn set_visible(&self, visible: bool) {
        unsafe {
            (*self.mapping.as_ptr())
                .visible
                .store(u32::from(visible), Ordering::Release)
        };
    }
}

impl Drop for GameSurface {
    fn drop(&mut self) {
        self.set_visible(false);
        unsafe { libc::munmap(self.mapping.as_ptr().cast(), self.bytes) };
    }
}
