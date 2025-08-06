use hyper::Request;
use hyper::Body;
use hyper_tls::HttpsConnector;
use hyper_proxy::{Proxy, ProxyConnector, Intercept};
use std::error::Error;
use tokio::time::{timeout, Duration};

static PROXY_ADDRESS: &str = "http://127.0.0.1:40001"; // Change to your proxy address
static DESTINATION_ADDRESS: &str = "https://ipv4.icanhazip.com/"; // Endpoint to test
static USER_AGENT: &str = "Rust Hyper Client";
static MAX_REQUESTS: usize = 2; // Number of concurrent requests
static CLIENT_TIMEOUT: Duration = Duration::from_secs(45);
static COMPARE_BODIES: bool = false; // Set to true to print the response body
static PRINT_BODIES: bool = false;


async fn make_request(
    client: hyper::client::Client<ProxyConnector<HttpsConnector<hyper::client::HttpConnector>>>,
    request_id: usize,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    println!("Starting request {} to proxy...", request_id);
    
    // Build the request
    let req = Request::builder()
        .method("GET")
        .uri(DESTINATION_ADDRESS)
        .header("User-Agent", &format!("{}{}", USER_AGENT, request_id))
        .body(Body::empty())?;

    // Add timeout to detect hanging connections
    let response_future = client.request(req);
    let resp = match timeout(CLIENT_TIMEOUT, response_future).await {
        Ok(result) => result?,
        Err(_) => {
            return Err(format!("Request {} timed out after {} seconds", request_id, CLIENT_TIMEOUT.as_secs()).into());
        }
    };

    // Get the response body as text
    let body_bytes = hyper::body::to_bytes(resp.into_body()).await?;
    let body = String::from_utf8(body_bytes.to_vec())?;
    let body = body.trim().to_string();
    
    println!("Request {} completed successfully", request_id);

    Ok(body)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    println!("🔍 Starting concurrent proxy test with {} requests...", MAX_REQUESTS);
    println!("  Proxy   : {}", PROXY_ADDRESS);
    println!("  Dest    : {}", DESTINATION_ADDRESS);
    println!("  Timeout : {}", CLIENT_TIMEOUT.as_secs());

    // Create an HTTPS connector
    let https = HttpsConnector::new();
    
    // Create a proxy configuration pointing to your proxy
    let proxy = Proxy::new(Intercept::All, PROXY_ADDRESS.parse()?);  // Changed to 40000 to test

    // Create a proxy connector that uses the HTTPS connector
    let proxy_connector = match ProxyConnector::from_proxy(https, proxy) {
        Ok(connector) => connector,
        Err(e) => {
            println!("❌ Failed to create proxy connector: {}", e);
            return Err(e.into());
        }
    };
    
    // Test proxy connectivity first
    // println!("🔍 Testing proxy connectivity...");
    
    // Create the client with the proxy connector
    let client = hyper::client::Client::builder().build::<_, hyper::body::Body>(proxy_connector);

    // Create MAX_REQUESTS concurrent requests
    let mut tasks = Vec::new();

    for i in 1..=MAX_REQUESTS {
        let client_clone = client.clone();
        let task = tokio::spawn(async move {
            (i, make_request(client_clone, i).await)
        });
        tasks.push(task);
    }

    // Wait for all requests to complete and collect results
    let mut successful_requests = 0;
    let mut failed_requests = 0;
    let mut all_bodies = Vec::new();
    let mut proxy_connection_errors = 0;

    println!("\nWaiting for all requests to complete...\n");

    for task in tasks {
        match task.await {
            Ok((request_id, result)) => {
                match result {
                    Ok(body) => {
                        successful_requests += 1;
                        all_bodies.push(body.clone());
                        if PRINT_BODIES {
                            println!("✅ Request {} body: {}", request_id, body);
                        } else {
                            println!("✅ Request {} body: [REDACTED - PRINT_BODIES is false]", request_id);
                        }
                    }
                    Err(e) => {
                        failed_requests += 1;
                        let error_str = e.to_string();
                        println!("❌ Request {} failed: {}", request_id, e);
                        
                        // Detailed error analysis
                        if error_str.contains("ConnectionRefused") || error_str.contains("tcp connect error") {
                            proxy_connection_errors += 1;
                            println!("   🔗 TCP connection to proxy ({}) failed for request {}", PROXY_ADDRESS, request_id);
                            println!("   💡 Make sure your proxy server is running and listening on port 40000");
                        } else if error_str.contains("timeout") {
                            println!("   ⏰ Request {} timed out - proxy may be unresponsive", request_id);
                        } else if error_str.contains("dns") {
                            println!("   🌐 DNS resolution failed for request {}", request_id);
                        } else if error_str.contains("tls") || error_str.contains("ssl") {
                            println!("   🔒 TLS/SSL error for request {}", request_id);
                        } else {
                            println!("   ❓ Unknown error type for request {}", request_id);
                        }
                    }
                }
            }
            Err(e) => {
                failed_requests += 1;
                println!("❌ Task error: {}", e);
            }
        }
    }

    // Summary
    println!("\n=== SUMMARY ===");
    println!("Total requests: {}", MAX_REQUESTS);
    println!("Successful: {}", successful_requests);
    println!("Failed: {}", failed_requests);
    
    if proxy_connection_errors > 0 {
        println!("🔗 Proxy connection errors: {}", proxy_connection_errors);
        println!("💡 To fix: Start a proxy server on {}", PROXY_ADDRESS);
        println!("   Example: squid, charles proxy, or any HTTP proxy");
    }
    
    if  COMPARE_BODIES && successful_requests > 0  {
        println!("Bodies received: {:?}", all_bodies);
        
        // Check if all bodies are the same (expected when using the same proxy)
        if all_bodies.iter().all(|body| body == &all_bodies[0]) {
            println!("✅ All requests returned the same body");
        } else {
            println!("⚠️  Different Bodies detected - this might indicate proxy issues or load balancing");
        }
    }
    
    if failed_requests > 0 {
        println!("⚠️  {} requests failed", failed_requests);
        if proxy_connection_errors == failed_requests {
            println!("🎯 All failures were proxy connection errors - check your proxy server");
        }
        return Err("Some requests failed".into());
    }

    println!("✅ All requests completed successfully through proxy!");
    Ok(())
}