use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt, chown};

use roost_helper::{Fleet, Request, SOCKET};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::OwnedWriteHalf;
use tokio::net::{UnixListener, UnixStream};

use crate::supervisor::{Service, Supervisor};

/// The macOS group of administrators.
const ADMIN: u32 = 80;
const LONGEST_REQUEST: u64 = 64 * 1024;

pub fn run() -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let supervisor = Supervisor::start().await?;
        let listener = listen()?;
        loop {
            let (stream, _) = listener.accept().await?;
            let supervisor = supervisor.clone();
            tokio::spawn(async move {
                if let Err(error) = answer(stream, &supervisor).await {
                    eprintln!("request: {error}");
                }
            });
        }
    })
}

fn listen() -> io::Result<UnixListener> {
    // Left behind by a previous run.
    let _ = fs::remove_file(SOCKET);
    // Until the lines below open it to administrators, only root can connect.
    let listener = UnixListener::bind(SOCKET)?;
    chown(SOCKET, None, Some(ADMIN))?;
    fs::set_permissions(SOCKET, Permissions::from_mode(0o660))?;
    Ok(listener)
}

async fn answer(stream: UnixStream, service: &impl Service) -> io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read.take(LONGEST_REQUEST));
    let mut line = String::new();
    read.read_line(&mut line).await?;
    let request = serde_json::from_str::<Request>(&line);
    let attends = matches!(request, Ok(Request::Attend));
    let outcome = match request {
        Ok(request) => service.handle(request).await,
        Err(error) => Err(format!("Unreadable request: {error}")),
    };
    let sent = reply(&mut write, &outcome).await;
    if attends {
        // The app has no more to say. Its end closes when it quits, crashes or is killed.
        let _ = tokio::io::copy(&mut read, &mut tokio::io::sink()).await;
        service.leave().await;
    }
    sent
}

async fn reply(write: &mut OwnedWriteHalf, outcome: &Result<Fleet, String>) -> io::Result<()> {
    let mut reply = serde_json::to_vec(outcome)?;
    reply.push(b'\n');
    write.write_all(&reply).await
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// Counts the apps in and out.
    #[derive(Default)]
    struct Doorman {
        arrived: Cell<u32>,
        left: Cell<u32>,
    }

    impl Service for Doorman {
        async fn handle(&self, request: Request) -> Result<Fleet, String> {
            if matches!(request, Request::Attend) {
                self.arrived.set(self.arrived.get() + 1);
            }
            Ok(Fleet {
                version: String::new(),
                connections: Vec::new(),
            })
        }

        async fn leave(&self) {
            self.left.set(self.left.get() + 1);
        }
    }

    /// Sends one request the way an app does and goes away without a word once it is answered.
    fn visit(request: &str) -> Doorman {
        let doorman = Doorman::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let (app, helper) = UnixStream::pair().unwrap();
            let app = async {
                let mut app = BufReader::new(app);
                app.write_all(request.as_bytes()).await.unwrap();
                let mut answer = String::new();
                app.read_line(&mut answer).await.unwrap();
                assert_eq!(
                    doorman.left.get(),
                    0,
                    "still there while it holds the connection"
                );
            };
            let (answered, ()) = tokio::join!(answer(helper, &doorman), app);
            answered.unwrap();
        });
        doorman
    }

    #[test]
    fn an_app_is_gone_when_its_connection_closes() {
        let doorman = visit("{\"op\":\"attend\"}\n");
        assert_eq!((doorman.arrived.get(), doorman.left.get()), (1, 1));
    }

    #[test]
    fn a_question_is_not_attendance() {
        let doorman = visit("{\"op\":\"fleet\"}\n");
        assert_eq!((doorman.arrived.get(), doorman.left.get()), (0, 0));
    }
}
