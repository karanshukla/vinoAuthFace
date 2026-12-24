use nix::fcntl::{open, OFlag};
use nix::sys::stat::Mode;
use std::os::fd::{AsRawFd, OwnedFd};
use libc::{c_void, mmap, munmap, pollfd, PROT_READ, MAP_SHARED, MAP_FAILED, POLLIN};
use anyhow::Result;

// x86_64 only: ioctl numbers and struct layouts are ABI-dependent. Other
// architectures need the `v4l` or `v4l2-sys` crates.
const VIDIOC_G_FMT: u64 = 0xc0d05604;
const VIDIOC_REQBUFS: u64 = 0xc0145608;
const VIDIOC_QUERYBUF: u64 = 0xc0585609;
const VIDIOC_QBUF: u64 = 0xc058560f;
const VIDIOC_DQBUF: u64 = 0xc0585611;
const VIDIOC_STREAMON: u64 = 0x40045612;
const VIDIOC_STREAMOFF: u64 = 0x40045613;
const VIDIOC_QUERYCAP: u64 = 0x80685600;

const _: () = assert!(std::mem::size_of::<v4l2_format>() == 208);
const _: () = assert!(std::mem::size_of::<v4l2_buffer>() == 88);
const _: () = assert!(std::mem::size_of::<v4l2_capability>() == 104);

const V4L2_BUF_TYPE_VIDEO_CAPTURE: u32 = 1;
const V4L2_MEMORY_MMAP: u32 = 1;

/// v4l2_fourcc('G','R','E','Y'): 8-bit greyscale.
const V4L2_PIX_FMT_GREY: u32 = 0x5945_5247;
/// v4l2_fourcc('Y','U','Y','V'): some IR sensors put the intensity in luma.
const V4L2_PIX_FMT_YUYV: u32 = 0x5659_5559;
/// v4l2_fourcc('Y','1','6',' '): 16-bit little-endian greyscale.
const V4L2_PIX_FMT_Y16: u32 = 0x2036_3159;

/// Formats `convert_frame_bytes` reads. Anything else (MJPEG, RGB) is refused
/// rather than compared as noise against a real template (pinned by
/// `tests::refuses_compressed_formats`).
fn supported_format(fourcc: u32) -> bool {
    matches!(fourcc, V4L2_PIX_FMT_GREY | V4L2_PIX_FMT_YUYV | V4L2_PIX_FMT_Y16)
}

pub fn fourcc_to_string(fourcc: u32) -> String {
    fourcc
        .to_le_bytes()
        .iter()
        .map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '?' })
        .collect()
}

/// Raw buffer bytes as 16-bit luma samples (pinned by
/// `tests::converts_each_supported_format_to_widened_luma`).
fn convert_frame_bytes(pixelformat: u32, bytes: &[u8]) -> Vec<u16> {
    match pixelformat {
        V4L2_PIX_FMT_YUYV => yuyv_luma(bytes).map(widen_8_bit).collect(),
        V4L2_PIX_FMT_Y16 => bytes.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect(),
        _ => bytes.iter().copied().map(widen_8_bit).collect(),
    }
}

/// Y0 U Y1 V ...: luma at even offsets.
fn yuyv_luma(bytes: &[u8]) -> impl Iterator<Item = u8> + '_ {
    bytes.iter().step_by(2).copied()
}

/// Bytes the visible image takes in a buffer. A driver may report more in
/// `bytesused`, and the detector and quality gates want exactly the image
/// (pinned by `tests::visible_bytes_leave_out_trailing_padding`).
fn visible_bytes(pixelformat: u32, width: u32, height: u32) -> usize {
    let bytes_per_sample = if pixelformat == V4L2_PIX_FMT_GREY { 1 } else { 2 };
    width as usize * height as usize * bytes_per_sample
}

/// 0..=255 onto 0..=65535, the range every format is read into.
fn widen_8_bit(sample: u8) -> u16 {
    sample as u16 * 257
}

/// Significant bits in a Y16 frame: its highest set bit, never below 8. UVC
/// doesn't say whether a 10- or 12-bit sensor's samples sit in the low or high
/// bits of the container (pinned by `tests::y16_depth_comes_from_the_highest_set_bit`,
/// `tests::a_dark_y16_frame_reads_as_8_bit`).
fn y16_bits(samples: &[u16]) -> u32 {
    let max = samples.iter().copied().max().unwrap_or(0);
    (16 - max.leading_zeros()).max(8)
}

/// Scale low-aligned Y16 samples up to the full 16-bit range, so a 10-bit
/// sensor doesn't read as `TooDark` (pinned by
/// `tests::low_aligned_y16_is_widened_and_msb_aligned_is_left_alone`).
fn widen_y16(samples: &mut [u16], bits: u32) {
    if bits < 16 {
        for s in samples {
            *s <<= 16 - bits;
        }
    }
}

/// Refuse implausible geometry from `G_FMT` before it sizes an allocation.
const MAX_DIMENSION: u32 = 8192;

/// Buffers to request. With one, the driver drops frames between `DQBUF` and
/// `QBUF`, so on a strobing sensor "the brighter of two" could be two unlit
/// frames; a ring keeps a buffer queued at all times.
const BUFFER_COUNT: u32 = 4;

/// Kernel `struct v4l2_format`: type, padding, then the 200-byte union.
#[repr(C)]
struct v4l2_format {
    type_: u32,
    _pad: [u8; 4],
    raw: [u8; 200],
}

fn make_v4l2_format(type_: u32, width: u32, height: u32, pixelformat: u32) -> v4l2_format {
    let mut fmt = v4l2_format {
        type_,
        _pad: [0; 4],
        raw: [0; 200],
    };
    let pix: &mut v4l2_pix_format = unsafe { &mut *(fmt.raw.as_mut_ptr() as *mut v4l2_pix_format) };
    pix.width = width;
    pix.height = height;
    pix.pixelformat = pixelformat;
    fmt
}

#[repr(C)]
struct v4l2_pix_format {
    width: u32,
    height: u32,
    pixelformat: u32,
    field: u32,
    bytesperline: u32,
    sizeimage: u32,
    colorspace: u32,
    priv_: u32,
    flags: u32,
    ycbcr_enc: u32,
    quantization: u32,
    xfer_func: u32,
}

#[repr(C)]
struct v4l2_requestbuffers {
    count: u32,
    type_: u32,
    memory: u32,
    reserved: [u32; 2],
}

/// Kernel `struct v4l2_buffer`.
#[repr(C)]
struct v4l2_buffer {
    index: u32,
    type_: u32,
    bytesused: u32,
    flags: u32,
    field: u32,
    timestamp: [i64; 2],      // struct timeval
    timecode: [u32; 4],       // struct v4l2_timecode: type, flags, frames, seconds, minutes, hours, userbits[4] → packed as 4 u32
    sequence: u32,
    memory: u32,
    m: u64,                   // union { offset, userptr, planes, fd }
    length: u32,
    reserved2: u32,
    reserved: u32,
}

#[derive(Clone)]
pub struct IrFrame {
    pub data: Vec<u16>,
    pub width: u32,
    pub height: u32,
}

impl IrFrame {
    /// Mean sample value, 0.0–65535.0.
    pub fn mean_intensity(&self) -> f64 {
        if self.data.is_empty() {
            return 0.0;
        }
        self.data.iter().map(|&v| v as f64).sum::<f64>() / self.data.len() as f64
    }
}

struct MappedBuffer {
    ptr: *mut c_void,
    length: usize,
}

pub struct Camera {
    fd: OwnedFd,
    buffers: Vec<MappedBuffer>,
    width: u32,
    height: u32,
    pixelformat: u32,
    stream_on: bool,
    /// Highest Y16 bit depth seen this session. Only rises, so an emitter-dark
    /// frame isn't scaled up once a lit one has set it.
    y16_bits: u32,
}

unsafe impl Send for Camera {}

impl Camera {
    pub fn open(device_path: &str) -> Result<Self> {
        let fd = open_device(device_path)?;

        // G_FMT, not S_FMT: setting a format re-inits IR sensors (~2s delay).
        let mut fmt = make_v4l2_format(V4L2_BUF_TYPE_VIDEO_CAPTURE, 0, 0, 0);
        ioctl(fd.as_raw_fd(), VIDIOC_G_FMT, &mut fmt as *mut _ as *mut c_void)?;
        let pix: &v4l2_pix_format = unsafe { &*(fmt.raw.as_ptr() as *const v4l2_pix_format) };
        let width = pix.width;
        let height = pix.height;
        let pixelformat = pix.pixelformat;

        if !supported_format(pixelformat) {
            return Err(anyhow::anyhow!(
                "{} reports pixel format '{}' ({:#010x}); expected GREY, YUYV or Y16 from an \
                 IR sensor",
                device_path,
                fourcc_to_string(pixelformat),
                pixelformat
            ));
        }
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(anyhow::anyhow!(
                "{} reports implausible frame geometry {}x{}",
                device_path,
                width,
                height
            ));
        }

        let mut reqbuf = v4l2_requestbuffers {
            count: BUFFER_COUNT,
            type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            memory: V4L2_MEMORY_MMAP,
            reserved: [0, 0],
        };
        ioctl(fd.as_raw_fd(), VIDIOC_REQBUFS, &mut reqbuf as *mut _ as *mut c_void)?;
        if reqbuf.count == 0 {
            return Err(anyhow::anyhow!("{} allocated no capture buffers", device_path));
        }

        // The driver may grant fewer than requested.
        let mut buffers: Vec<MappedBuffer> = Vec::with_capacity(reqbuf.count as usize);
        for index in 0..reqbuf.count {
            let mut buf = v4l2_buffer {
                index,
                type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                memory: V4L2_MEMORY_MMAP,
                ..unsafe { std::mem::zeroed() }
            };
            ioctl(fd.as_raw_fd(), VIDIOC_QUERYBUF, &mut buf as *mut _ as *mut c_void)?;

            let length = buf.length as usize;
            let offset = buf.m as libc::off_t;
            let ptr = unsafe {
                mmap(
                    std::ptr::null_mut(),
                    length,
                    PROT_READ,
                    MAP_SHARED,
                    fd.as_raw_fd(),
                    offset,
                )
            };
            if ptr == MAP_FAILED {
                for b in &buffers {
                    unsafe { munmap(b.ptr, b.length) };
                }
                return Err(anyhow::anyhow!("mmap failed for buffer {index}"));
            }
            buffers.push(MappedBuffer { ptr, length });
        }

        Ok(Self { fd, buffers, width, height, pixelformat, stream_on: false, y16_bits: 8 })
    }

    /// `/dev/videoN` for the device this descriptor is open on, whatever the
    /// path it was opened by names now. The kernel doesn't reuse `N` while the
    /// descriptor is open, so sysfs lookups on it describe this camera.
    pub fn node(&self) -> Result<String> {
        node_of(&self.fd)
    }

    /// Queue every buffer and start streaming; a no-op once streaming.
    /// Calling it before `capture_frame` moves the sensor's warm-up off the
    /// critical path.
    pub fn start_stream(&mut self) -> Result<()> {
        if self.stream_on {
            return Ok(());
        }
        for index in 0..self.buffers.len() as u32 {
            let buf = v4l2_buffer {
                index,
                type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                memory: V4L2_MEMORY_MMAP,
                ..unsafe { std::mem::zeroed() }
            };
            ioctl(self.fd.as_raw_fd(), VIDIOC_QBUF, &buf as *const _ as *mut c_void)?;
        }
        let stream_type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
        ioctl(self.fd.as_raw_fd(), VIDIOC_STREAMON, &stream_type as *const _ as *mut c_void)?;
        self.stream_on = true;
        Ok(())
    }

    /// Hand back every frame the driver has already finished, so the next
    /// read is fresh rather than the ring's oldest.
    pub fn discard_queued(&mut self) {
        if !self.stream_on {
            return;
        }
        // Bounded only against a driver that keeps reporting readiness.
        for _ in 0..self.buffers.len() {
            let mut pfd = pollfd { fd: self.fd.as_raw_fd(), events: POLLIN, revents: 0 };
            if unsafe { libc::poll(&mut pfd, 1, 0) } <= 0 {
                break;
            }
            let mut buf = v4l2_buffer {
                type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
                memory: V4L2_MEMORY_MMAP,
                ..unsafe { std::mem::zeroed() }
            };
            if ioctl(self.fd.as_raw_fd(), VIDIOC_DQBUF, &mut buf as *mut _ as *mut c_void).is_err() {
                break;
            }
            if ioctl(self.fd.as_raw_fd(), VIDIOC_QBUF, &mut buf as *mut _ as *mut c_void).is_err() {
                break;
            }
        }
    }

    pub fn capture_frame(&mut self, timeout_ms: i32) -> Result<IrFrame> {
        self.start_stream()?;

        let mut pfd = pollfd {
            fd: self.fd.as_raw_fd(),
            events: POLLIN,
            revents: 0,
        };
        let poll_ret = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if poll_ret < 0 {
            return Err(anyhow::anyhow!("poll failed: {}", std::io::Error::last_os_error()));
        }
        if poll_ret == 0 {
            return Err(anyhow::anyhow!("Capture timed out after {}ms", timeout_ms));
        }

        let mut buf = v4l2_buffer {
            type_: V4L2_BUF_TYPE_VIDEO_CAPTURE,
            memory: V4L2_MEMORY_MMAP,
            ..unsafe { std::mem::zeroed() }
        };
        if ioctl(self.fd.as_raw_fd(), VIDIOC_DQBUF, &mut buf as *mut _ as *mut c_void).is_err() {
            let err = std::io::Error::last_os_error();
            return Err(anyhow::anyhow!("Failed to capture frame: {}", err));
        }

        let index = buf.index as usize;
        let Some(mapped) = self.buffers.get(index) else {
            return Err(anyhow::anyhow!(
                "driver dequeued buffer index {index}, only {} are mapped",
                self.buffers.len()
            ));
        };

        // `bytesused` comes from the driver and sizes an unsafe read: clamp it
        // to the mapping.
        let bytes_used = (buf.bytesused as usize).min(mapped.length);
        if bytes_used < buf.bytesused as usize {
            tracing::warn!(
                reported = buf.bytesused,
                mapped = mapped.length,
                "driver reported more bytes than the buffer holds; truncating"
            );
        }
        let image_bytes = bytes_used.min(visible_bytes(self.pixelformat, self.width, self.height));
        let data_slice = unsafe { std::slice::from_raw_parts(mapped.ptr as *const u8, image_bytes) };
        let mut data = convert_frame_bytes(self.pixelformat, data_slice);
        if self.pixelformat == V4L2_PIX_FMT_Y16 {
            let bits = y16_bits(&data).max(self.y16_bits);
            if bits != self.y16_bits {
                tracing::debug!(bits, "Y16 bit depth");
                self.y16_bits = bits;
            }
            widen_y16(&mut data, bits);
        }

        let _ = ioctl(self.fd.as_raw_fd(), VIDIOC_QBUF, &mut buf as *mut _ as *mut c_void);

        let expected = self.width as usize * self.height as usize;
        if data.len() < expected {
            return Err(anyhow::anyhow!(
                "short frame: got {} samples, expected {} for {}x{} {}",
                data.len(),
                expected,
                self.width,
                self.height,
                fourcc_to_string(self.pixelformat)
            ));
        }

        Ok(IrFrame { data, width: self.width, height: self.height })
    }

    /// The brighter of two consecutive frames.
    ///
    /// IR modules commonly strobe the illuminator, alternating lit and
    /// near-black frames (the reference ASUS sensor: 48–96 vs 2–8 of 255 at
    /// 15 fps). Equalisation turns a dark frame's noise into a high-contrast
    /// field, and a fixed capture interval can lock onto the dark phase. This
    /// avoids both without assuming a strobe exists.
    pub fn capture_illuminated_frame(&mut self, timeout_ms: i32) -> Result<IrFrame> {
        self.discard_queued();
        let first = self.capture_frame(timeout_ms)?;

        let second = match self.capture_frame(timeout_ms) {
            Ok(f) => f,
            Err(e) => {
                tracing::debug!("second frame of pair failed, using the first: {e}");
                return Ok(first);
            }
        };

        let (a, b) = (first.mean_intensity(), second.mean_intensity());
        tracing::trace!(first_mean = a, second_mean = b, "illumination pair");
        Ok(if b > a { second } else { first })
    }

    fn stop_stream(&mut self) {
        if self.stream_on {
            let stream_type = V4L2_BUF_TYPE_VIDEO_CAPTURE;
            let _ = ioctl(self.fd.as_raw_fd(), VIDIOC_STREAMOFF, &stream_type as *const _ as *mut c_void);
            self.stream_on = false;
        }
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.stop_stream();
        for b in &self.buffers {
            unsafe { munmap(b.ptr, b.length) };
        }
    }
}

pub fn capture_ir_frame(device_path: &str, timeout_ms: i32) -> Result<IrFrame> {
    let mut cam = Camera::open(device_path)?;
    let frame = cam.capture_illuminated_frame(timeout_ms)?;
    cam.stop_stream();
    Ok(frame)
}

/// Close-on-exec: the template unseal runs a helper while the camera is opening
/// on another thread, and that helper must not inherit the device.
fn open_device(device_path: &str) -> Result<OwnedFd> {
    open(device_path, OFlag::O_RDWR | OFlag::O_CLOEXEC, Mode::empty())
        .map_err(|e| anyhow::anyhow!("Failed to open {}: {}", device_path, e))
}

/// The `/dev` name the kernel gives the character device `fd` is open on
/// (pinned by `tests::an_open_device_is_named_after_its_descriptor`). An
/// error once the device is unplugged.
fn node_of(fd: &OwnedFd) -> Result<String> {
    let rdev = nix::sys::stat::fstat(fd)?.st_rdev;
    let link = format!("/sys/dev/char/{}:{}", libc::major(rdev), libc::minor(rdev));
    let sysfs = std::fs::canonicalize(&link).map_err(|e| anyhow::anyhow!("failed to resolve {link}: {e}"))?;
    let name = sysfs.file_name().ok_or_else(|| anyhow::anyhow!("{} has no file name", sysfs.display()))?;
    Ok(format!("/dev/{}", name.to_string_lossy()))
}

fn ioctl(fd: i32, request: u64, arg: *mut c_void) -> Result<i32> {
    let ret = unsafe { libc::ioctl(fd, request as libc::Ioctl, arg) };
    if ret < 0 {
        Err(anyhow::anyhow!("ioctl failed: {}", std::io::Error::last_os_error()))
    } else {
        Ok(ret)
    }
}

/// Kernel `struct v4l2_capability`.
#[repr(C)]
struct v4l2_capability {
    driver: [u8; 16],
    card: [u8; 32],
    bus_info: [u8; 32],
    version: u32,
    capabilities: u32,
    device_caps: u32,
    reserved: [u32; 3],
}

pub struct CameraCaps {
    pub driver: String,
    pub card: String,
}

fn cstr_to_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Driver and card name via `VIDIOC_QUERYCAP`. Touches no buffers or stream
/// state, so it is safe against a device already in use elsewhere.
pub fn query_caps(device_path: &str) -> Result<CameraCaps> {
    let fd = open_device(device_path)?;
    let mut cap: v4l2_capability = unsafe { std::mem::zeroed() };
    ioctl(fd.as_raw_fd(), VIDIOC_QUERYCAP, &mut cap as *mut _ as *mut c_void)?;
    Ok(CameraCaps { driver: cstr_to_string(&cap.driver), card: cstr_to_string(&cap.card) })
}

/// Current width, height and FourCC via `VIDIOC_G_FMT`, without the buffer
/// setup `Camera::open` does.
pub fn query_format(device_path: &str) -> Result<(u32, u32, u32)> {
    let fd = open_device(device_path)?;
    let mut fmt = make_v4l2_format(V4L2_BUF_TYPE_VIDEO_CAPTURE, 0, 0, 0);
    ioctl(fd.as_raw_fd(), VIDIOC_G_FMT, &mut fmt as *mut _ as *mut c_void)?;
    let pix: &v4l2_pix_format = unsafe { &*(fmt.raw.as_ptr() as *const v4l2_pix_format) };
    Ok((pix.width, pix.height, pix.pixelformat))
}

/// Every `/dev/videoN` under `/sys/class/video4linux`, in numeric order.
pub fn list_video_devices() -> Vec<String> {
    let mut devices: Vec<String> = std::fs::read_dir("/sys/class/video4linux")
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| e.file_name().to_str().map(|s| format!("/dev/{s}")))
                .collect()
        })
        .unwrap_or_default();
    devices.sort_by_key(|p| p.trim_start_matches("/dev/video").parse::<u32>().unwrap_or(u32::MAX));
    devices
}

/// USB vendor:product ID, found by walking up from the device's bus path (a
/// USB *interface*) to the parent USB *device* that carries `idVendor`. Not
/// every capture device is USB, so failure here is normal, not an error in
/// the device.
pub fn usb_ids(video_path: &str) -> Result<(String, String)> {
    let bus_path = device_bus_path(video_path)?;
    let mut dir = std::path::PathBuf::from(&bus_path);
    loop {
        let (vendor, product) = (dir.join("idVendor"), dir.join("idProduct"));
        if vendor.is_file() && product.is_file() {
            return Ok((
                std::fs::read_to_string(vendor)?.trim().to_string(),
                std::fs::read_to_string(product)?.trim().to_string(),
            ));
        }
        dir = match dir.parent() {
            Some(p) => p.to_path_buf(),
            None => anyhow::bail!("no idVendor/idProduct above {bus_path}"),
        };
    }
}

/// Physical bus path a V4L2 device is attached to, from its canonicalised
/// sysfs `device` link (e.g. `/sys/devices/pci0000:00/0000:00:14.0/usb3/3-7/3-7:1.2`).
///
/// This is the identity udev's `ID_PATH` derives from: the port chain the
/// device is wired to. A spoofed device can claim the real camera's VID/PID
/// but cannot sit on the same port at the same time. Read from sysfs directly
/// because a PAM-invoked process has no guaranteed `PATH` for `udevadm`.
pub fn device_bus_path(video_path: &str) -> Result<String> {
    let link = format!("/sys/class/video4linux/{}/device", video_kernel_name(video_path)?);
    let bus_path = std::fs::canonicalize(&link)
        .map_err(|e| anyhow::anyhow!("failed to resolve {link}: {e}"))?;
    Ok(bus_path.to_string_lossy().into_owned())
}

/// The V4L2 `index` attribute. UVC cameras often expose a capture node and a
/// metadata node at the *same* bus path, so the path alone is not enough.
pub fn device_capture_index(video_path: &str) -> Result<u32> {
    let path = format!("/sys/class/video4linux/{}/index", video_kernel_name(video_path)?);
    let raw = std::fs::read_to_string(&path)
        .map_err(|e| anyhow::anyhow!("failed to read {path}: {e}"))?;
    raw.trim()
        .parse()
        .map_err(|e| anyhow::anyhow!("bad index value in {path}: {e}"))
}

/// Kernel name (`videoN`) behind a device path, following symlinks such as the
/// `/dev/face-auth-ir` link `pin-camera.sh` creates.
fn video_kernel_name(video_path: &str) -> Result<String> {
    let real = std::fs::canonicalize(video_path)
        .map_err(|e| anyhow::anyhow!("failed to resolve {video_path}: {e}"))?;
    let name = real
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("{} has no file name", real.display()))?;
    Ok(name.to_string_lossy().into_owned())
}

/// Does this V4L2 device name look like an IR sensor? Whole words only
/// (pinned by `tests::recognises_ir_camera_names`,
/// `tests::does_not_match_ir_inside_unrelated_words`).
pub fn name_suggests_ir(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| word == "ir" || word == "infrared")
}

/// Not a virtual (v4l2loopback) node. Any local user can write frames into a
/// loopback node and its name is a module parameter, so one is never
/// auto-detected or accepted from a user's config. Root can still name one in
/// the system config.
pub fn is_physical(path: &str) -> bool {
    device_bus_path(path).is_ok_and(|p| !p.contains("/virtual/"))
}

/// Native greyscale: an IR sensor whose sysfs name says nothing useful
/// ("Integrated_Webcam_FHD: Integrat"). RGB webcams don't stream GREY or Y16.
fn streams_greyscale(path: &str) -> bool {
    query_format(path)
        .is_ok_and(|(_, _, fourcc)| matches!(fourcc, V4L2_PIX_FMT_GREY | V4L2_PIX_FMT_Y16))
}

fn looks_like_ir(path: &str, name: &str) -> bool {
    is_physical(path) && (name_suggests_ir(name) || streams_greyscale(path))
}

/// IR capture devices, best candidate first. Each is opened first: UVC
/// cameras put a metadata node that takes no frames under the same name.
pub fn enumerate_ir_cameras() -> Vec<(String, String)> {
    let base = std::path::Path::new("/sys/class/video4linux");
    let mut candidates: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            let Ok(name) = std::fs::read_to_string(entry.path().join("name")) else {
                continue;
            };
            let name = name.trim().to_string();
            let Some(device_name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let path = format!("/dev/{}", device_name);
            if !looks_like_ir(&path, &name) {
                continue;
            }
            candidates.push((path, name));
        }
    }
    candidates.sort_by_key(|(path, name)| candidate_rank(path, name));
    candidates
        .into_iter()
        .filter(|(path, _)| Camera::open(path).is_ok())
        .collect()
}

/// An IR name ahead of a format-only match, then numerically by node
/// (pinned by `tests::ir_names_rank_first_then_nodes_numerically`).
fn candidate_rank(path: &str, name: &str) -> (bool, u32, String) {
    let node = path.trim_start_matches("/dev/video").parse::<u32>().unwrap_or(u32::MAX);
    (!name_suggests_ir(name), node, path.to_owned())
}

pub fn detect_ir_camera() -> Option<String> {
    enumerate_ir_cameras()
        .into_iter()
        .next()
        .map(|(path, _)| path)
}

/// Is `path` a real IR capture device on this machine? Lets an unprivileged
/// setting choose among the sensors present, never another video source: a
/// node directly under `/dev`, physical, IR by name or format, and opening as
/// a supported capture node.
pub fn is_ir_capture_device(path: &str) -> bool {
    let Some(node) = path.strip_prefix("/dev/") else {
        return false;
    };
    if node.is_empty() || node.contains('/') || node.contains("..") {
        return false;
    }

    let name_path = std::path::Path::new("/sys/class/video4linux")
        .join(node)
        .join("name");
    let Ok(name) = std::fs::read_to_string(name_path) else {
        return false;
    };
    if !looks_like_ir(path, name.trim()) {
        return false;
    }

    Camera::open(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_fds_close_on_exec() {
        let fd = open_device("/dev/null").unwrap();
        let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFD) };
        assert_eq!(flags & libc::FD_CLOEXEC, libc::FD_CLOEXEC);
    }

    #[test]
    fn an_open_device_is_named_after_its_descriptor() {
        let link = std::env::temp_dir().join(format!("face-auth-node-{}", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink("/dev/null", &link).unwrap();
        let fd = open_device(link.to_str().unwrap()).unwrap();
        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink("/dev/zero", &link).unwrap();
        assert_eq!(node_of(&fd).unwrap(), "/dev/null", "the link's new target must not count");
        std::fs::remove_file(&link).unwrap();
    }

    #[test]
    fn visible_bytes_leave_out_trailing_padding() {
        assert_eq!(visible_bytes(V4L2_PIX_FMT_GREY, 640, 400), 256_000);
        assert_eq!(visible_bytes(V4L2_PIX_FMT_YUYV, 640, 400), 512_000);
        assert_eq!(visible_bytes(V4L2_PIX_FMT_Y16, 640, 400), 512_000);
    }

    #[test]
    fn recognises_ir_camera_names() {
        assert!(name_suggests_ir("Integrated IR Camera"));
        assert!(name_suggests_ir("Chicony USB2.0 Camera: Infrared"));
        assert!(name_suggests_ir("ir-camera"));
        assert!(name_suggests_ir("IR"));
    }

    #[test]
    fn converts_each_supported_format_to_widened_luma() {
        assert_eq!(convert_frame_bytes(V4L2_PIX_FMT_GREY, &[0, 1, 255]), vec![0, 257, 65535]);
        assert_eq!(convert_frame_bytes(V4L2_PIX_FMT_YUYV, &[10, 99, 20, 99]), vec![2570, 5140]);
        assert_eq!(convert_frame_bytes(V4L2_PIX_FMT_Y16, &[0x34, 0x12]), vec![0x1234]);
    }

    #[test]
    fn y16_depth_comes_from_the_highest_set_bit() {
        assert_eq!(y16_bits(&[0, 1023, 5]), 10);
        assert_eq!(y16_bits(&[4095]), 12);
        assert_eq!(y16_bits(&[0xff00]), 16);
    }

    #[test]
    fn a_dark_y16_frame_reads_as_8_bit() {
        assert_eq!(y16_bits(&[3, 20]), 8);
        assert_eq!(y16_bits(&[]), 8);
    }

    #[test]
    fn low_aligned_y16_is_widened_and_msb_aligned_is_left_alone() {
        let mut ten = vec![0, 512, 1023];
        widen_y16(&mut ten, 10);
        assert_eq!(ten, vec![0, 512 << 6, 1023 << 6]);
        let mut full = vec![0x1234, 0xffff];
        widen_y16(&mut full, 16);
        assert_eq!(full, vec![0x1234, 0xffff]);
    }

    #[test]
    fn refuses_compressed_formats() {
        let mjpg = u32::from_le_bytes(*b"MJPG");
        assert!(!supported_format(mjpg));
        assert_eq!(fourcc_to_string(mjpg), "MJPG");
        assert!(supported_format(V4L2_PIX_FMT_GREY));
    }

    #[test]
    fn does_not_match_ir_inside_unrelated_words() {
        assert!(!name_suggests_ir("Virtual Camera"));
        assert!(!name_suggests_ir("Logitech BRIO"));
        assert!(!name_suggests_ir("Integrated Webcam"));
        assert!(!name_suggests_ir("Mirror Cam"));
    }

    #[test]
    fn ir_names_rank_first_then_nodes_numerically() {
        let mut nodes = [
            ("/dev/video10", "Integrated Webcam"),
            ("/dev/video9", "Integrated Webcam"),
            ("/dev/video12", "IR Camera"),
        ];
        nodes.sort_by_key(|(path, name)| candidate_rank(path, name));
        assert_eq!(nodes.map(|(path, _)| path), ["/dev/video12", "/dev/video9", "/dev/video10"]);
    }
}
