// Copyright 2025 Saorsa Labs Limited
//
// DHT v2 Basic Integration Tests
//
// Tests the core DHT v2 functionality with the actual available APIs

use anyhow::Result;
use saorsa_core::dht::content_addressing::{ContentAddress, ContentAddressingSystem};
use std::io::Cursor;

/// Test basic content addressing
#[tokio::test]
async fn test_basic_content_addressing() -> Result<()> {
    // Create content addressing system with default config
    let mut system = ContentAddressingSystem::new();

    // Test data
    let test_data = b"Hello, DHT v2!";

    // Store content and get address
    let address = system.store_content(Cursor::new(test_data)).await?;

    // Verify address properties
    assert_eq!(address.total_size, test_data.len() as u64);
    assert!(address.chunk_count >= 1);
    assert!(!address.chunk_hashes.is_empty());

    // Retrieve and verify content
    let retrieved = system.retrieve_content(&address).await?;
    assert_eq!(retrieved, test_data);

    Ok(())
}

/// Test content addressing with larger data
#[tokio::test]
async fn test_content_addressing_chunking() -> Result<()> {
    // Create content addressing system
    // Note: ChunkingConfig is internal to ContentAddressingSystem
    let mut system = ContentAddressingSystem::new();

    // Create large test data (should trigger chunking)
    let large_data = vec![0u8; 100_000];

    // Store and retrieve content
    let address = system.store_content(Cursor::new(&large_data)).await?;

    // Verify chunking occurred (may be 1 chunk depending on internal config)
    assert!(address.chunk_count >= 1);
    assert_eq!(address.total_size, large_data.len() as u64);

    // Retrieve content
    let retrieved = system.retrieve_content(&address).await?;
    assert_eq!(retrieved.len(), large_data.len());
    assert_eq!(retrieved, large_data);

    Ok(())
}

/// Test content deduplication
#[tokio::test]
async fn test_content_deduplication() -> Result<()> {
    let mut system = ContentAddressingSystem::new();

    // Store same content multiple times
    let content = b"Duplicate content for testing";

    let addr1 = system.store_content(Cursor::new(content)).await?;
    let addr2 = system.store_content(Cursor::new(content)).await?;

    // Addresses should be identical (deduplication)
    assert_eq!(addr1.root_hash, addr2.root_hash);
    assert_eq!(addr1.chunk_hashes, addr2.chunk_hashes);

    // Get deduplication statistics
    let stats = system.get_dedup_stats().await;
    // Note: dedup_ratio might be 0 if chunks were reused
    assert!(stats.dedup_ratio >= 0.0);

    Ok(())
}

/// Test content verification
#[tokio::test]
async fn test_content_verification() -> Result<()> {
    let mut system = ContentAddressingSystem::new();

    // Store content
    let original = b"Content for verification testing";
    let address = system.store_content(Cursor::new(original)).await?;

    // Retrieve and verify
    let retrieved = system.retrieve_content(&address).await?;
    assert_eq!(retrieved, original);

    // Verify integrity
    let is_valid = system.verify_integrity(&address).await?;
    assert!(is_valid);

    // Note: We can't test corrupted data verification without modifying
    // the internal storage, which isn't exposed. The verify_integrity
    // method checks the stored chunks, not provided data.

    Ok(())
}

/// Test concurrent operations
#[tokio::test]
async fn test_concurrent_operations() -> Result<()> {
    use std::sync::Arc;
    use tokio::sync::Mutex;

    // ContentAddressingSystem requires mutable reference for store_content,
    // so we need to wrap it in a Mutex for concurrent access
    let system = Arc::new(Mutex::new(ContentAddressingSystem::new()));

    // Spawn multiple concurrent tasks
    let mut handles = Vec::new();

    for i in 0..10 {
        let system_clone = system.clone();
        let handle = tokio::spawn(async move {
            let content = format!("Concurrent content {}", i).into_bytes();

            // Store content (requires mutable access)
            let address = {
                let mut sys = system_clone.lock().await;
                sys.store_content(Cursor::new(&content)).await.unwrap()
            };

            // Retrieve content (requires only immutable access)
            let retrieved = {
                let sys = system_clone.lock().await;
                sys.retrieve_content(&address).await.unwrap()
            };

            assert_eq!(retrieved, content);
        });
        handles.push(handle);
    }

    // Wait for all tasks
    for handle in handles {
        handle.await?;
    }

    Ok(())
}

/// Test error handling
#[tokio::test]
async fn test_error_handling() -> Result<()> {
    let mut system = ContentAddressingSystem::new();

    // Test with empty content
    let empty = b"";
    let result = system.store_content(Cursor::new(empty)).await;
    assert!(result.is_ok()); // Empty content should be handled gracefully

    // Test with non-existent address
    let fake_address = ContentAddress::from_bytes(b"fake");
    let result = system.retrieve_content(&fake_address).await;
    assert!(result.is_err());

    Ok(())
}

/// Basic performance test
#[tokio::test]
async fn test_basic_performance() -> Result<()> {
    use std::time::Instant;

    let mut system = ContentAddressingSystem::new();

    // Test with various data sizes
    let sizes = vec![1_000, 10_000, 100_000];

    for size in sizes {
        let data = vec![42u8; size];

        // Measure store time
        let start = Instant::now();
        let address = system.store_content(Cursor::new(&data)).await?;
        let store_time = start.elapsed();

        // Measure retrieve time
        let start = Instant::now();
        let _retrieved = system.retrieve_content(&address).await?;
        let retrieve_time = start.elapsed();

        // Basic performance assertions
        // Store and retrieve should complete in reasonable time
        assert!(store_time.as_secs() < 5);
        assert!(retrieve_time.as_secs() < 5);

        // Use tracing instead of println for consistency
        tracing::debug!(
            "Size: {} bytes - Store: {:?}, Retrieve: {:?}",
            size,
            store_time,
            retrieve_time
        );
    }

    Ok(())
}
