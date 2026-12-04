use std::{collections::HashMap, future::Future, pin::Pin, task::Poll, time::Duration};

use futures_util::StreamExt;
use shipstern::{stop, Handler, HandlerResult};
use shipstern_core::Pubkey;
use shipstern_proto::{
    prost::{Message, Name},
    prost_types::Any,
    stream::{
        self,
        program_streams_server::{ProgramStreams, ProgramStreamsServer},
        SubscribeManyRequest, SubscribeRequest, SubscribeUpdate,
    },
    tonic::{self, transport, Request, Response, Status},
    tonic_reflection,
};
use tokio::{
    sync::broadcast,
    task::{JoinError, JoinHandle},
};
use tokio_stream::wrappers::{errors::BroadcastStreamRecvError, BroadcastStream};

use super::config::GrpcConfig;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("gRPC transport error")]
    Transport(#[from] transport::Error),
    #[error("Server task panicked")]
    Panic(#[from] JoinError),
    #[error("gRPC reflection service error")]
    Reflection(#[from] tonic_reflection::server::Error),
}

#[derive(Debug)]
pub struct GrpcHandler(pub(super) broadcast::Sender<Any>);

impl<T: Message + Name + Sync, R: Sync> Handler<T, R> for GrpcHandler {
    async fn handle(&self, value: &T, _raw: &R) -> HandlerResult<()> {
        self.0.send(Any::from_msg(value)?).ok();
        Ok(())
    }
}

pub type Receiver = broadcast::Receiver<Any>;
pub type Channels<V = Box<[Receiver]>> = HashMap<Pubkey, V>;

pub(super) struct Service(Channels);

#[tonic::async_trait]
impl ProgramStreams for Service {
    type SubscribeManyStream = futures_util::stream::SelectAll<ReceiverStream>;
    type SubscribeStream = futures_util::stream::SelectAll<ReceiverStream>;

    async fn subscribe(
        &self,
        request: Request<SubscribeRequest>,
    ) -> Result<Response<Self::SubscribeStream>, Status> {
        let pubkey: Pubkey = request.into_inner().program.parse().map_err(
            |e: shipstern_core::KeyFromStrError| {
                Status::new(tonic::Code::InvalidArgument, e.to_string())
            },
        )?;

        let rxs = self.get(&pubkey)?;

        let stream = futures_util::stream::select_all(rxs.iter().map(new_receiver_stream));

        Ok(Response::new(stream))
    }

    async fn subscribe_many(
        &self,
        request: Request<SubscribeManyRequest>,
    ) -> Result<Response<Self::SubscribeManyStream>, Status> {
        let pubkeys: Vec<Pubkey> = request
            .into_inner()
            .programs
            .iter()
            .map(|p| {
                p.parse().map_err(|e: shipstern_core::KeyFromStrError| {
                    Status::new(tonic::Code::InvalidArgument, e.to_string())
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        // A program listed twice must still send each update only once.
        let mut seen = std::collections::HashSet::new();
        let rxs = pubkeys
            .iter()
            .filter(|key| seen.insert(*key))
            .map(|key| self.get(key))
            .collect::<Result<Vec<_>, _>>()?;
        let rxs: Vec<_> = rxs.into_iter().flatten().collect();

        let stream = futures_util::stream::select_all(rxs.iter().map(|rx| new_receiver_stream(rx)));

        Ok(Response::new(stream))
    }
}

impl Service {
    /// An unknown program is an error, so a client that asks for the wrong one
    /// is not left waiting on a stream that ends at once.
    fn get(&self, program: &Pubkey) -> Result<&[Receiver], Status> {
        self.0
            .get(program)
            .map(AsRef::as_ref)
            .ok_or_else(|| Status::not_found(format!("no parser registered for program {program}")))
    }
}

pub type ReceiverStream =
    futures_util::stream::Map<BroadcastStream<Any>, fn(RecvItem) -> UpdateItem>;

type RecvItem = Result<Any, BroadcastStreamRecvError>;
type UpdateItem = Result<SubscribeUpdate, Status>;

fn new_receiver_stream(rx: &Receiver) -> ReceiverStream {
    BroadcastStream::new(rx.resubscribe()).map(into_update)
}

// A lagged receiver has already dropped messages. Ending the response with an
// error tells the client about the gap so it can resubscribe, instead of
// silently continuing with missing data.
fn into_update(item: RecvItem) -> UpdateItem {
    match item {
        Ok(parsed) => Ok(SubscribeUpdate {
            parsed: Some(parsed),
        }),
        Err(BroadcastStreamRecvError::Lagged(skipped)) => Err(Status::data_loss(format!(
            "client lagged behind and missed {skipped} updates"
        ))),
    }
}

/// How long [`Server::stop`] waits for open subscriptions to finish. A client
/// that stopped reading keeps its stream open, so past this the server is
/// dropped instead.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct Server(stop::StopTx, JoinHandle<Result<(), transport::Error>>);

#[inline]
fn flatten_error<T>(res: Result<Result<T, transport::Error>, JoinError>) -> Result<T, Error> {
    Ok(res??)
}

impl Future for Server {
    type Output = Result<(), Error>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.1).poll(cx).map(flatten_error)
    }
}

impl Server {
    pub fn run(config: GrpcConfig, desc_sets: &[&[u8]], channels: Channels) -> Result<Self, Error> {
        let GrpcConfig { address } = config;

        let mut reflection = tonic_reflection::server::Builder::configure()
            .register_encoded_file_descriptor_set(stream::DESCRIPTOR_SET);

        for desc in desc_sets {
            reflection = reflection.register_encoded_file_descriptor_set(desc);
        }

        let reflection = reflection.build_v1alpha()?;

        let (stop, rx) = stop::channel();
        Ok(Self(
            stop,
            tokio::task::spawn(async move {
                transport::Server::builder()
                    .add_service(reflection)
                    .add_service(ProgramStreamsServer::new(Service(channels)))
                    .serve_with_shutdown(address, rx.as_unit())
                    .await
            }),
        ))
    }

    pub async fn stop(self) -> Result<(), Error> { self.stop_within(SHUTDOWN_GRACE).await }

    async fn stop_within(self, grace: Duration) -> Result<(), Error> {
        let Self(stop, mut task) = self;
        stop.maybe_send();

        if let Ok(res) = tokio::time::timeout(grace, &mut task).await {
            return flatten_error(res);
        }

        // Tonic serves each connection on its own task, so a stalled one lives
        // on until its client goes away or the Tokio runtime is dropped.
        tracing::warn!(
            grace_secs = grace.as_secs(),
            "gRPC clients did not close within the shutdown grace period; dropping the server"
        );
        task.abort();

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use futures_util::StreamExt;
    use shipstern_proto::prost_types::Any;

    use super::*;

    const PROGRAM: &str = "11111111111111111111111111111111";

    fn msg(n: u8) -> Any {
        Any {
            type_url: "test".into(),
            value: vec![n],
        }
    }

    #[tokio::test]
    async fn lagged_client_gets_data_loss_instead_of_panicking() {
        let (tx, rx) = broadcast::channel(2);
        let channels = Channels::from([(PROGRAM.parse().unwrap(), Box::from([rx]))]);

        let mut stream = Service(channels)
            .subscribe(Request::new(SubscribeRequest {
                program: PROGRAM.into(),
            }))
            .await
            .unwrap()
            .into_inner();

        for n in 0..5 {
            tx.send(msg(n)).unwrap();
        }

        let err = stream.next().await.unwrap().unwrap_err();
        assert_eq!(err.code(), tonic::Code::DataLoss);
    }

    #[tokio::test]
    async fn bind_failure_is_reported_promptly() {
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = taken.local_addr().unwrap();

        let server = Server::run(GrpcConfig { address }, &[], Channels::new()).unwrap();

        let res = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("server should fail to bind quickly");
        assert!(matches!(res, Err(Error::Transport(_))));
    }

    #[tokio::test]
    async fn subscribe_many_sends_each_update_once_for_a_repeated_program() {
        let (tx, rx) = broadcast::channel(4);
        let channels = Channels::from([(PROGRAM.parse().unwrap(), Box::from([rx]))]);

        let stream = Service(channels)
            .subscribe_many(Request::new(SubscribeManyRequest {
                programs: vec![PROGRAM.into(), PROGRAM.into()],
            }))
            .await
            .unwrap()
            .into_inner();

        tx.send(Any {
            type_url: "test".into(),
            value: vec![1],
        })
        .unwrap();
        drop(tx);

        let updates: Vec<_> = stream.collect().await;
        assert_eq!(updates.len(), 1);
    }

    #[tokio::test]
    async fn subscribing_to_an_unserved_program_is_not_found() {
        const OTHER: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";

        let (_tx, rx) = broadcast::channel(1);
        let service = Service(Channels::from([(
            PROGRAM.parse().unwrap(),
            Box::from([rx]),
        )]));

        let Err(one) = service
            .subscribe(Request::new(SubscribeRequest {
                program: OTHER.into(),
            }))
            .await
        else {
            panic!("an unserved program must not stream");
        };
        assert_eq!(one.code(), tonic::Code::NotFound);

        let Err(many) = service
            .subscribe_many(Request::new(SubscribeManyRequest {
                programs: vec![PROGRAM.into(), OTHER.into()],
            }))
            .await
        else {
            panic!("an unserved program must not stream");
        };
        assert_eq!(many.code(), tonic::Code::NotFound);
    }

    /// A client that subscribes and then never reads fills its flow-control
    /// window, so its stream can't finish and graceful shutdown never ends.
    #[tokio::test]
    async fn stop_does_not_wait_forever_on_a_client_that_stopped_reading() {
        use shipstern_proto::stream::program_streams_client::ProgramStreamsClient;

        let address = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();

        let (tx, rx) = broadcast::channel(64);
        let channels = Channels::from([(PROGRAM.parse().unwrap(), Box::from([rx]))]);
        let server = Server::run(GrpcConfig { address }, &[], channels).unwrap();

        let endpoint = transport::Endpoint::from_shared(format!("http://{address}"))
            .unwrap()
            .initial_stream_window_size(65_535)
            .initial_connection_window_size(65_535);
        let mut client = loop {
            if let Ok(channel) = endpoint.connect().await {
                break ProgramStreamsClient::new(channel);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };

        let _unread = client
            .subscribe(SubscribeRequest {
                program: PROGRAM.into(),
            })
            .await
            .unwrap();

        for _ in 0..32 {
            tx.send(Any {
                type_url: "test".into(),
                value: vec![0; 64 * 1024],
            })
            .unwrap();
        }
        drop(tx);

        let stopped = tokio::time::timeout(
            Duration::from_secs(5),
            server.stop_within(Duration::from_millis(200)),
        )
        .await
        .expect("stop must give up on a client that stopped reading");
        assert!(stopped.is_ok(), "{stopped:?}");
    }
}
