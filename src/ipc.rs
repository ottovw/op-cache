#[cfg(unix)]
mod imp {
    use std::fs;
    use std::io;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use tokio::net::{UnixListener, UnixStream};

    pub type ClientStream = UnixStream;
    pub type ServerStream = UnixStream;

    pub struct Listener {
        inner: UnixListener,
    }

    pub fn endpoint_display(path: &Path) -> String {
        path.display().to_string()
    }

    pub fn cleanup_endpoint(path: &Path) -> io::Result<()> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err),
        }
    }

    pub fn bind(path: &Path) -> io::Result<Listener> {
        cleanup_endpoint(path)?;

        let old_umask = unsafe { libc::umask(0o177) };
        let bind_result = UnixListener::bind(path);
        unsafe { libc::umask(old_umask) };

        let listener = bind_result?;

        if let Err(err) = fs::set_permissions(path, fs::Permissions::from_mode(0o600)) {
            let _ = cleanup_endpoint(path);
            return Err(err);
        }

        Ok(Listener { inner: listener })
    }

    impl Listener {
        pub async fn accept(&mut self) -> io::Result<ServerStream> {
            let (stream, _addr) = self.inner.accept().await?;
            Ok(stream)
        }
    }

    pub async fn connect(path: &Path) -> io::Result<ClientStream> {
        UnixStream::connect(path).await
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsString;
    use std::io;
    use std::mem;
    use std::path::Path;

    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };

    pub type ClientStream = NamedPipeClient;
    pub type ServerStream = NamedPipeServer;

    pub struct Listener {
        pipe_name: OsString,
        server: NamedPipeServer,
    }

    pub fn endpoint_display(path: &Path) -> String {
        path.display().to_string()
    }

    pub fn cleanup_endpoint(_path: &Path) -> io::Result<()> {
        Ok(())
    }

    pub fn bind(path: &Path) -> io::Result<Listener> {
        let pipe_name = path.as_os_str().to_os_string();
        let server = ServerOptions::new()
            .first_pipe_instance(true)
            .create(&pipe_name)?;

        Ok(Listener { pipe_name, server })
    }

    impl Listener {
        pub async fn accept(&mut self) -> io::Result<ServerStream> {
            self.server.connect().await?;
            let next = ServerOptions::new().create(&self.pipe_name)?;
            Ok(mem::replace(&mut self.server, next))
        }
    }

    pub async fn connect(path: &Path) -> io::Result<ClientStream> {
        ClientOptions::new().open(path)
    }
}

pub use imp::{
    bind, cleanup_endpoint, connect, endpoint_display, ClientStream, Listener, ServerStream,
};
