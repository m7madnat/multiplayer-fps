use std::net::{SocketAddr, UdpSocket};
// (no time utilities needed here)

use crate::messages::{Header, MAX_PACKET, pack_header_and, unpack_header_and};

pub struct Net {
    sock: UdpSocket,
}

impl Net {
    /// AR: عمل bind لسوكِت UDP غير حاجب (مثال العميل: "0.0.0.0:0").
    /// EN: Bind a non-blocking UDP socket (client usually binds "0.0.0.0:0").
    pub fn bind(addr: &str) -> std::io::Result<Self> {
        let sock = UdpSocket::bind(addr)?;
        sock.set_nonblocking(true)?;
        Ok(Self { sock })
    }

    /// AR: recv_from خام — يُرجع عدد البايتات + العنوان.
    /// EN: Raw recv_from — returns byte count and source address.
    pub fn recv_raw(&self, buf: &mut [u8]) -> std::io::Result<(usize, SocketAddr)> {
        self.sock.recv_from(buf)
    }

    /// AR: send_raw مع فحص الحجم.
    /// EN: send_raw with size check.
    pub fn send_raw(&self, to: SocketAddr, data: &[u8]) -> std::io::Result<()> {
        if data.len() > MAX_PACKET {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "packet too large"));
        }
        let _ = self.sock.send_to(data, to)?;
        Ok(())
    }

    /// AR: Pack (Header+Msg) ثم أرسل.
    /// EN: Pack (Header+Msg) and send.
    pub fn send_msg<T: serde::Serialize>(&self, to: SocketAddr, hdr: &Header, msg: &T) -> std::io::Result<()> {
        let pkt = pack_header_and(hdr, msg);
        self.send_raw(to, &pkt)
    }

    /// AR: فك حزمة بأمان — يمنع panic إذا البيانات تالفة.
    /// EN: Safe unpack — prevents panic on malformed data.
    pub fn try_unpack<T: serde::de::DeserializeOwned>(&self, data: &[u8]) -> Option<(Header, T)> {
        if data.is_empty() || data.len() > MAX_PACKET {
            return None;
        }
        std::panic::catch_unwind(|| unpack_header_and::<T>(data)).ok()
    }

    /// AR: الوصول للسوكِت نفسه (إذا لزم).
    /// EN: Access the underlying socket if needed.
    pub fn socket(&self) -> &UdpSocket { &self.sock }
}

/// AR: متتبّع بسيط للموثوقية (seq/ack/ack_bits) للعميل.
/// EN: Lightweight reliability tracker for the client.
#[derive(Default, Debug, Clone, Copy)]
pub struct ClientRel {
    pub next_seq: u32,        // AR: seq سنرسله | EN: next seq to send
    pub last_recv_seq: u32,   // AR: أكبر seq استلمناه | EN: highest seq received
    pub ack_bits: u32,        // AR: خريطة آخر 32 seq    | EN: bitmap for previous 32
}

impl ClientRel {
    /// AR: استدعِها عند استلام رأس من السيرفر لتحديث ack_bits.
    /// EN: Call on receive to update ack_bits from incoming header.seq.
    pub fn on_recv(&mut self, incoming_seq: u32) {
        if seq_more_recent(incoming_seq, self.last_recv_seq) {
            let diff = incoming_seq.wrapping_sub(self.last_recv_seq);
            if diff >= 32 {
                self.ack_bits = 0;
            } else {
                self.ack_bits = (self.ack_bits << diff) | (1u32 << (diff - 1));
            }
            self.last_recv_seq = incoming_seq;
        } else {
            let idx = self.last_recv_seq.wrapping_sub(incoming_seq).wrapping_sub(1);
            if idx < 32 {
                self.ack_bits |= 1u32 << idx;
            }
        }
    }

    /// AR: جهّز Header للإرسال (يزيد seq ويملأ ack/ack_bits).
    /// EN: Make a Header for sending (increments seq and fills ack/ack_bits).
    pub fn make_header(&mut self, time_ms: u32) -> Header {
        let hdr = Header {
            seq: self.next_seq,
            ack: self.last_recv_seq,
            ack_bits: self.ack_bits,
            time_ms,
        };
        self.next_seq = self.next_seq.wrapping_add(1);
        hdr
    }
}

/// AR: مقارنة تسلسلات مع دعم الالتفاف (wrap-around).
/// EN: Compare seq numbers with wrap-around awareness.
#[inline]
fn seq_more_recent(s1: u32, s2: u32) -> bool {
    let diff = s1.wrapping_sub(s2);
    diff != 0 && diff < 0x8000_0000
}
