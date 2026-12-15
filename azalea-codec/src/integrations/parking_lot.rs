use parking_lot::{Mutex, RwLock};

use crate::{
    Codec, Ops,
    error::{ReadResult, WriteResult},
};

impl<T: Codec> Codec for Mutex<T> {
    type Incomplete = T::Incomplete;
    fn codec_read<O: Ops>(ops: &O) -> ReadResult<Self> {
        T::codec_read(ops).map(Mutex::new)
    }
    fn codec_write<O: Ops>(&self) -> WriteResult<O> {
        self.lock().codec_write()
    }
}

impl<T: Codec> Codec for RwLock<T> {
    type Incomplete = T::Incomplete;
    fn codec_read<O: Ops>(ops: &O) -> ReadResult<Self> {
        T::codec_read(ops).map(RwLock::new)
    }
    fn codec_write<O: Ops>(&self) -> WriteResult<O> {
        self.read().codec_write()
    }
}
