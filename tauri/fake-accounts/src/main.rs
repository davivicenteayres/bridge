use std::io;

use fake_accounts::Fake;

#[tokio::main]
async fn main() -> io::Result<()> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let (origin, port, name, photo) = match given.as_slice() {
        [origin, port, name] => (origin, port, name, None),
        [origin, port, name, photo] => (origin, port, name, Some(photo.as_str())),
        _ => return Err(io::Error::other("fake-accounts ORIGIN PORT NAME [PHOTO]")),
    };
    let port = port.parse().map_err(io::Error::other)?;
    let fake = Fake::new(origin)?;
    fake.the_person_is(name, photo);
    fake.serve(port).await?.1.await.map_err(io::Error::other)
}
