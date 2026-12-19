use super::*;

/// Result payload delivered by `wgpu` asynchronous buffer mapping callbacks.
pub(crate) type MapResult = Result<(), BufferAsyncError>;

/// MPSC channel endpoints carrying a [`MapResult`] from the `wgpu` map callback.
pub(crate) type MapChannel = (Sender<MapResult>, Receiver<MapResult>);
