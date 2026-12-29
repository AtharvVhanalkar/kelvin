use std::os::raw::c_int;

use libz_sys as z;

struct StreamCompressor {
    stream: Box<z::z_stream>,
    out: Vec<u8>,
    ended: bool,
}

impl StreamCompressor {
    fn new() -> StreamCompressor {
        let mut slot = Box::new(std::mem::MaybeUninit::<z::z_stream>::zeroed());
        let started = unsafe {
            z::deflateInit2_(slot.as_mut_ptr(), 9, z::Z_DEFLATED, 15, 8, z::Z_DEFAULT_STRATEGY, z::zlibVersion(), std::mem::size_of::<z::z_stream>() as c_int)
        };
        assert_eq!(started, z::Z_OK, "zlib starts");
        let stream = unsafe { Box::from_raw(Box::into_raw(slot) as *mut z::z_stream) };
        StreamCompressor { stream, out: Vec::new(), ended: false }
    }

    fn feed(&mut self, data: &[u8]) {
        let mut remaining = data;
        while !remaining.is_empty() {
            let chunk = remaining.len().min(u32::MAX as usize);
            self.stream.next_in = remaining.as_ptr() as *mut u8;
            self.stream.avail_in = chunk as u32;
            while self.stream.avail_in > 0 {
                let old = self.out.len();
                self.out.reserve(65536);
                let capacity = (self.out.capacity() - old).min(u32::MAX as usize);
                self.stream.next_out = self.out.spare_capacity_mut().as_mut_ptr() as *mut u8;
                self.stream.avail_out = capacity as u32;
                let before = self.stream.avail_out;
                let before_in = self.stream.avail_in;
                let result = unsafe { z::deflate(&mut *self.stream, z::Z_NO_FLUSH) };
                let produced = (before - self.stream.avail_out) as usize;
                unsafe { self.out.set_len(old + produced) };
                assert!(result == z::Z_OK || result == z::Z_BUF_ERROR, "zlib deflates");
                assert!(produced > 0 || self.stream.avail_in < before_in, "zlib makes progress");
            }
            remaining = &remaining[chunk..];
        }
    }

    fn finish(mut self) -> Vec<u8> {
        self.stream.next_in = std::ptr::null_mut();
        self.stream.avail_in = 0;
        loop {
            let old = self.out.len();
            self.out.reserve(65536);
            let capacity = (self.out.capacity() - old).min(u32::MAX as usize);
            self.stream.next_out = self.out.spare_capacity_mut().as_mut_ptr() as *mut u8;
            self.stream.avail_out = capacity as u32;
            let before = self.stream.avail_out;
            let result = unsafe { z::deflate(&mut *self.stream, z::Z_FINISH) };
            let produced = (before - self.stream.avail_out) as usize;
            unsafe { self.out.set_len(old + produced) };
            if result == z::Z_STREAM_END {
                break;
            }
            assert_eq!(result, z::Z_OK, "zlib finishes");
        }
        unsafe { z::deflateEnd(&mut *self.stream) };
        self.ended = true;
        std::mem::take(&mut self.out)
    }
}

impl Drop for StreamCompressor {
    fn drop(&mut self) {
        if !self.ended {
            unsafe { z::deflateEnd(&mut *self.stream) };
        }
    }
}

pub fn start(receiver: std::sync::mpsc::Receiver<Vec<u8>>) -> crate::threads::Pending<Vec<u8>> {
    crate::threads::detached(move || {
        let mut compressor = StreamCompressor::new();
        for chunk in receiver {
            compressor.feed(&chunk);
        }
        compressor.finish()
    })
}
