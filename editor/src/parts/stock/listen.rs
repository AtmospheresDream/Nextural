use crate::view::assets::Sources;
use crate::window::Waker;
use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::{NonNull, null, null_mut};
use std::sync::{Arc, mpsc};

#[repr(C)]
#[derive(Default)]
struct Spec {
    format: u32,
    channels: i32,
    rate: i32,
}

unsafe extern "C" {
    fn SDL_InitSubSystem(flags: u32) -> bool;
    fn SDL_QuitSubSystem(flags: u32);
    fn SDL_IOFromConstMem(mem: *const c_void, len: usize) -> *mut c_void;
    fn SDL_LoadWAV_IO(
        src: *mut c_void,
        close: bool,
        spec: *mut Spec,
        data: *mut *mut u8,
        len: *mut u32,
    ) -> bool;
    fn SDL_free(data: *mut c_void);
    fn SDL_OpenAudioDeviceStream(
        device: u32,
        spec: *const Spec,
        callback: *const c_void,
        user: *mut c_void,
    ) -> *mut c_void;
    fn SDL_PutAudioStreamData(stream: *mut c_void, data: *const c_void, len: i32) -> bool;
    fn SDL_FlushAudioStream(stream: *mut c_void) -> bool;
    fn SDL_ResumeAudioStreamDevice(stream: *mut c_void) -> bool;
    fn SDL_DestroyAudioStream(stream: *mut c_void);
}

const AUDIO: u32 = 0x10;

struct Stream(NonNull<c_void>);

impl Drop for Stream {
    fn drop(&mut self) {
        unsafe {
            SDL_DestroyAudioStream(self.0.as_ptr());
            SDL_QuitSubSystem(AUDIO);
        }
    }
}

fn play(wav: &[u8]) -> Option<Stream> {
    let mut spec = Spec::default();
    let (mut data, mut size) = (null_mut(), 0);
    unsafe {
        let input = NonNull::new(SDL_IOFromConstMem(wav.as_ptr().cast(), wav.len()))?;
        if !SDL_LoadWAV_IO(input.as_ptr(), true, &mut spec, &mut data, &mut size) {
            return None;
        }
        let opened = || {
            if !SDL_InitSubSystem(AUDIO) {
                return None;
            }
            let Some(ptr) = NonNull::new(SDL_OpenAudioDeviceStream(
                u32::MAX,
                &spec,
                null(),
                null_mut(),
            )) else {
                SDL_QuitSubSystem(AUDIO);
                return None;
            };
            let stream = Stream(ptr);
            let ptr = ptr.as_ptr();
            let bytes = (spec.format & 255) / 8;
            let limit =
                8 * spec.rate.clamp(0, 192000) as u32 * spec.channels.clamp(0, 2) as u32 * bytes;
            (SDL_PutAudioStreamData(ptr, data.cast(), size.min(limit) as i32)
                && SDL_FlushAudioStream(ptr)
                && SDL_ResumeAudioStreamDevice(ptr))
            .then_some(stream)
        };
        let stream = opened();
        SDL_free(data.cast());
        stream
    }
}

#[derive(Default)]
pub(super) struct Player {
    stream: Option<Stream>,
    result: Option<mpsc::Receiver<Option<Vec<u8>>>>,
    name: String,
}

fn sound_paths(name: &str) -> [String; 3] {
    ["sound_dyn", "sound", "sound_glob"].map(|dir| format!("data3/{dir}/{name}.wav"))
}

impl Player {
    pub(super) fn ask(&mut self, game: Option<PathBuf>, files: Arc<Sources>, name: &str) {
        *self = Self::default();
        let (tx, rx) = mpsc::channel();
        self.result = Some(rx);
        self.name = name.into();
        let name = self.name.clone();
        std::thread::spawn(move || {
            let paths = sound_paths(&name);
            let bytes = paths.iter().find_map(|p| files.read(p)).or_else(|| {
                let stock = nxmap::Stock::open(&game?).ok()?;
                paths.iter().find_map(|p| stock.read(p).ok())
            });
            if tx.send(bytes).is_ok() {
                Waker.wake()
            }
        });
    }
    pub(super) fn tick(&mut self) -> Option<String> {
        let reply = self.result.as_ref()?.try_recv();
        if matches!(reply, Err(mpsc::TryRecvError::Empty)) {
            return None;
        }
        self.result = None;
        let Some(wav) = reply.ok().flatten() else {
            return Some(format!(
                "Cannot find {}.wav in the mod or the game.",
                self.name
            ));
        };
        self.stream = play(&wav);
        self.stream.is_none().then(|| {
            format!(
                "Cannot play {}.wav. Check the sound device and the file.",
                self.name
            )
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    #[test]
    #[ignore = "use the dummy SDL audio driver and a private game copy"]
    fn plays_a_game_sound() {
        assert_eq!(std::env::var("SDL_AUDIO_DRIVER").unwrap(), "dummy");
        let game = std::env::var_os("QUARRY_TEST_GAME").unwrap();
        let stock = nxmap::Stock::open(std::path::Path::new(&game)).unwrap();
        let wav = super::sound_paths("armorbonus")
            .iter()
            .find_map(|path| stock.read(path).ok())
            .unwrap();
        assert!(super::play(&wav).is_some());
        assert!(super::play(b"not a sound").is_none());
    }
}
