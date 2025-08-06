use hyper::Request;
use hyper::Body;
use hyper_tls::HttpsConnector;
use hyper_proxy::{Proxy, ProxyConnector, Intercept};
use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    // Create an HTTPS connector
    let https = HttpsConnector::new();
    
    // Create a proxy configuration
    let proxy = Proxy::new(Intercept::All, "http://127.0.0.1:40000".parse()?);
    
    // Create a proxy connector that uses the HTTPS connector
    let proxy_connector = ProxyConnector::from_proxy(https, proxy)?;
    
    // Create the client with the proxy connector
    let client = hyper::client::Client::builder().build::<_, hyper::body::Body>(proxy_connector);

    // Build the request
    let req = Request::builder()
        .method("GET")
        .uri("https://ipv4.icanhazip.com")
        .header("User-Agent", "Rust Hyper Client")
        .body(Body::empty())?;

    // Send the request
    let resp = client.request(req).await?;

    // Get the response body as text
    let body_bytes = hyper::body::to_bytes(resp.into_body()).await?;
    let body = String::from_utf8(body_bytes.to_vec())?;

    // Print the IP address
    println!("Your IP address is: {}", body.trim());

    Ok(())
}