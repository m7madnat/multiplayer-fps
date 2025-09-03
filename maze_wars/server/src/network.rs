// server/src/network.rs
// EN: Thin UDP wrapper that respects MAX_PACKET and avoids panics on bad data.
// AR: غلاف بسيط لـ UDP يراعي MAX_PACKET ويتجنب الأعطال عند وجود بيانات تالفة.

use std::net::{SocketAddr, UdpSocket};

use crate::messages::{Header, MAX_PACKET, pack_header_and, unpack_header_and};

pub struct Net {
    sock: UdpSocket,
}

impl Net {
    /// EN: Bind a non-blocking UDP socket.
    /// AR: عمل bind لسوكِت UDP غير حاجب.
    pub fn bind(addr: &str) -> std::io::Result<Self> {
        let sock = UdpSocket::bind(addr)?;
        sock.set_nonblocking(true)?;
        Ok(Self { sock })
    }

    /// EN: Receive into provided buffer, returns (n, from) or None if no data.
    /// AR: استقبال ضمن البافر المُعطى، يرجع (n, from) أو None إن لم تصل بيانات.
    pub fn recv(&self, buf: &mut [u8]) -> Option<(usize, SocketAddr)> {
        match self.sock.recv_from(buf) {
            Ok((n, from)) if n > 0 && n <= buf.len() => Some((n, from)),
            _ => None,
        }
    }

    /// EN: Send raw bytes (size-checked).
    /// AR: إرسال بايتات خام (مع فحص الحجم).
    pub fn send_raw(&self, to: SocketAddr, data: &[u8]) -> std::io::Result<()> {
        if data.len() > MAX_PACKET {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "packet too large"));
        }
        let _ = self.sock.send_to(data, to)?;
        Ok(())
    }

    /// EN: Pack (Header + Msg) and send.
    /// AR: تعبئة (Header + رسالة) ثم الإرسال.
    pub fn send_msg<T: serde::Serialize>(&self, to: SocketAddr, hdr: &Header, msg: &T) -> std::io::Result<()> {
        let pkt = pack_header_and(hdr, msg);
        self.send_raw(to, &pkt)
    }

    /// EN: Safe unpack: shields against panic if bytes are corrupt.
    /// AR: فكّ آمن: يمنع الـ panic لو البايتات تالفة.
    pub fn try_unpack<T: serde::de::DeserializeOwned>(&self, data: &[u8]) -> Option<(Header, T)> {
        if data.is_empty() || data.len() > MAX_PACKET {
            return None;
        }
        std::panic::catch_unwind(|| unpack_header_and::<T>(data)).ok()
    }

    /// EN: Expose underlying socket if you need direct calls (optional).
    /// AR: إتاحة الوصول للسوكِت داخليًا عند الحاجة (اختياري).
    pub fn socket(&self) -> &UdpSocket {
        &self.sock
    }
}
