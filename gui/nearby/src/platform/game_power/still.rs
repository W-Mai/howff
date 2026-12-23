//! One bounded thumbnail of the current game at the pause edge.
//! All display identifiers come from the kernel. The caller supplies no paths,
//! handles, offsets or process IDs.
use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::path::PathBuf;

fn owner() -> Option<u32> {
    let clients = fs::read_to_string("/sys/kernel/debug/dri/0/clients").ok()?;
    let pid = clients.lines().skip(1).find_map(|line| {
        let mut fields = line.split_ascii_whitespace();
        fields.next()?;
        let pid = fields.next()?.parse::<u32>().ok()?;
        (fields.next()? == "0" && fields.next()? == "y").then_some(pid)
    })?;
    let task = PathBuf::from(format!("/proc/{pid}"));
    let exe = fs::read_link(task.join("exe")).ok()?;
    let base = howff_platform::arkos::application::ASSETS
        .path()
        .join("retroarch");
    if exe != base.join("retroarch") && exe != base.join("retroarch32") {
        return None;
    }
    let own = fs::read_to_string("/proc/self/cgroup").ok()?;
    let unit = own.lines().find_map(|line| {
        line.split_once(":/system.slice/howff-solo-")
            .map(|(_, scope)| scope)
    })?;
    let session = unit.strip_suffix(".service")?;
    if session.len() != 32
        || !session.bytes().all(|ch| ch.is_ascii_hexdigit())
        || fs::read_to_string(task.join("cgroup")).ok()? != own
    {
        return None;
    }
    Some(pid)
}

// The ArkOS KMS ABI uses fixed-width, pointer-free records except for the
// caller-provided list of CRTC identifiers in GETRESOURCES.
#[repr(C)]
#[derive(Default)]
struct Resources {
    fb_ids: u64,
    crtc_ids: u64,
    connectors: u64,
    encoders: u64,
    fb_count: u32,
    crtc_count: u32,
    limits: [u32; 6],
}
#[repr(C)]
#[derive(Default)]
struct Crtc {
    connectors: u64,
    count: u32,
    id: u32,
    fb: u32,
    geometry: [u32; 21],
}
#[repr(C)]
#[derive(Default)]
struct Frame {
    id: u32,
    width: u32,
    height: u32,
    pitch: u32,
    bits: u32,
    depth: u32,
    handle: u32,
}
#[repr(C)]
#[derive(Default)]
struct Map {
    handle: u32,
    padding: u32,
    offset: u64,
}

const _: () = {
    assert!(size_of::<Resources>() == 64);
    assert!(size_of::<Crtc>() == 104);
    assert!(size_of::<Frame>() == 28);
    assert!(size_of::<Map>() == 16);
};

pub(super) fn read() -> Option<Vec<u8>> {
    let master = owner()?;
    let device = File::options()
        .read(true)
        .write(true)
        .open("/dev/dri/card0")
        .ok()?;
    let fd = device.as_raw_fd();
    let mut ids = [0u32; 8];
    let mut list = Resources {
        crtc_ids: ids.as_mut_ptr() as u64,
        crtc_count: 8,
        ..Default::default()
    };
    // SAFETY: the DRM request sizes match the initialized C records, and the
    // only writable array stays alive and exclusively borrowed during the call.
    if unsafe { libc::ioctl(fd, libc::_IOWR::<Resources>(100, 0xa0), &mut list) } != 0
        || list.crtc_count > 8
    {
        return None;
    }
    let mut frame = Frame::default();
    for id in ids.into_iter().take(list.crtc_count as usize) {
        let mut crtc = Crtc {
            id,
            ..Default::default()
        };
        // SAFETY: GETCRTC only writes the supplied drm_mode_crtc.
        if unsafe { libc::ioctl(fd, libc::_IOWR::<Crtc>(100, 0xa1), &mut crtc) } == 0
            && crtc.fb != 0
        {
            frame.id = crtc.fb;
            break;
        }
    }
    // SAFETY: GETFB returns a device-local GEM handle, released by closing fd.
    if frame.id == 0
        || unsafe { libc::ioctl(fd, libc::_IOWR::<Frame>(100, 0xad), &mut frame) } != 0
        || !matches!((frame.width, frame.height), (640, 480) | (480, 320))
        || frame.bits != 32
        || frame.handle == 0
        || !(frame.width * 4..=4096).contains(&frame.pitch)
    {
        return None;
    }
    let mut map = Map {
        handle: frame.handle,
        ..Default::default()
    };
    // SAFETY: MAP_DUMB returns an offset for the handle returned by GETFB.
    if unsafe { libc::ioctl(fd, libc::_IOWR::<Map>(100, 0xb3), &mut map) } != 0 {
        return None;
    }
    let size = (frame.pitch * frame.height) as usize;
    // SAFETY: the mapping is read-only, limited to the validated visible rows.
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            size,
            libc::PROT_READ,
            libc::MAP_SHARED,
            fd,
            map.offset as libc::off_t,
        )
    };
    if ptr == libc::MAP_FAILED {
        return None;
    }
    // The scanout is uncached. Read each selected pair of scanlines in order,
    // then reduce from cache instead of alternating between two device rows.
    let mut rows = [[0u8; 640 * 4]; 2];
    let mut pixels = Vec::with_capacity(super::PHOTO_BYTES);
    for y in 0..super::PHOTO_HEIGHT {
        let first = y * frame.height / super::PHOTO_HEIGHT;
        for (dy, row) in rows.iter_mut().enumerate() {
            let offset = (first as usize + dy) * frame.pitch as usize;
            for (i, chunk) in row[..frame.width as usize * 4]
                .chunks_exact_mut(16)
                .enumerate()
            {
                // SAFETY: both supported widths are multiples of four pixels.
                // The verified pitch covers the full row and the last source
                // pair ends inside the mapping. Use an integer load on aligned
                // scanlines because volatile arrays can lower to byte loads.
                let block = unsafe {
                    let src = ptr.cast::<u8>().add(offset + i * 16);
                    let wide = src.cast::<u128>();
                    if wide.is_aligned() {
                        wide.read_volatile().to_ne_bytes()
                    } else {
                        src.cast::<[u8; 16]>().read_volatile()
                    }
                };
                chunk.copy_from_slice(&block);
            }
        }
        for x in 0..super::PHOTO_WIDTH {
            let i = (x * frame.width / super::PHOTO_WIDTH) as usize * 4;
            let average = |j: usize| {
                let sum = u16::from(rows[0][j])
                    + u16::from(rows[0][j + 4])
                    + u16::from(rows[1][j])
                    + u16::from(rows[1][j + 4]);
                ((sum + 2) / 4) as u8
            };
            pixels.extend_from_slice(&[average(i + 2), average(i + 1), average(i), 255]);
        }
    }
    // SAFETY: the mapping is no longer referenced.
    unsafe {
        libc::munmap(ptr, size);
    }
    (owner()? == master).then_some(pixels)
}
