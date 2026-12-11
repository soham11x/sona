use serde_json::json;
use sona::{audio::render, lang::parse, Result};
use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    session: sona::session::Session,
    source: Vec<u8>,
    info: Vec<u8>,
    samples: Vec<f32>,
}
thread_local! {static BUFFERS:RefCell<Buffers>=RefCell::default();}

#[no_mangle]
pub extern "C" fn source_buffer(len: u32) -> *mut u8 {
    BUFFERS.with_borrow_mut(|b| {
        b.source.resize(len as usize, 0);
        b.source.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn evaluate() -> usize {
    BUFFERS.with_borrow_mut(|b| {
        b.samples.clear();
        let result = (|| -> Result<_> {
            let source = std::str::from_utf8(&b.source).map_err(|e| e.to_string())?;
            let score = parse(source)?;
            let audio = render(&score, "mixer.master", None, score.strict())?;
            let mut info = audio.metrics("mixer.master")?;
            info["sample_rate"] = json!(audio.rate);
            info["frames"] = json!(audio.samples.len());
            b.samples
                .extend(audio.samples.into_iter().flatten().map(|v| v as f32));
            Ok(info)
        })();
        b.info = result
            .unwrap_or_else(|e| json!({"ok":false,"error":e}))
            .to_string()
            .into_bytes();
        b.info.len()
    })
}
#[no_mangle]
pub extern "C" fn mcp_request() -> usize {
    BUFFERS.with_borrow_mut(|buffers| {
        let line = String::from_utf8_lossy(&buffers.source);
        buffers.info = sona::protocol::request(&mut buffers.session, &line)
            .map(|reply| reply.to_string().into_bytes())
            .unwrap_or_default();
        buffers.info.len()
    })
}

#[no_mangle]
pub extern "C" fn info_buffer() -> *const u8 {
    BUFFERS.with_borrow(|b| b.info.as_ptr())
}
#[no_mangle]
pub extern "C" fn audio_buffer() -> *const f32 {
    BUFFERS.with_borrow(|b| b.samples.as_ptr())
}
