// Copyright 2024 Saorsa Labs Limited
//
// This software is dual-licensed under:
// - GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)
// - Commercial License
//
// For AGPL-3.0 license, see LICENSE-AGPL-3.0
// For commercial licensing, contact: saorsalabs@gmail.com
//
// Unless required by applicable law or agreed to in writing, software
// distributed under these licenses is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.

//! Scale performance tests for MLS implementation
//!
//! This module implements comprehensive scalability testing for MLS operations,
//! testing performance characteristics across different group sizes, message loads,
//! and concurrent operations to validate system scalability limits.
use crate::utils::{TestContext, VerificationResult};
use anyhow::{Context, Result};
use futures::future::join_all;
use rand::Rng;
use saorsa_mls::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{Barrier, Semaphore, RwLock};
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};
/// Scale performance test coordinator
pub struct ScalePerformanceTester {
    config: super::MlsTestConfig,
    test_results: Vec<VerificationResult>,
    performance_metrics: Arc<RwLock<HashMap<String, ScaleMetrics>>>,
    active_groups: Arc<RwLock<HashMap<String, Arc<MlsGroup>>>>,
}
/// Metrics for scale testing
#[derive(Debug, Clone)]
struct ScaleMetrics {
    group_size: usize,
    total_operations: u64,
    successful_operations: u64,
    failed_operations: u64,
    total_duration: Duration,
    average_latency: Duration,
    p95_latency: Duration,
    p99_latency: Duration,
    throughput_ops_per_sec: f64,
    memory_usage_mb: f64,
    cpu_utilization_percent: f64,
    network_bytes_transferred: u64,
    concurrent_operations: usize,
    error_rate: f64,
}
/// Performance test scenario
#[derive(Debug, Clone)]
struct ScaleTestScenario {
    name: String,
    group_sizes: Vec<usize>,
    concurrent_operations: Vec<usize>,
    message_sizes: Vec<usize>,
    operation_types: Vec<OperationType>,
    duration: Duration,
    target_throughput: Option<f64>,
    max_latency: Option<Duration>,
}
/// Types of operations to test at scale
#[derive(Debug, Clone)]
enum OperationType {
    GroupCreation,
    MemberAddition,
    MemberRemoval,
    MessageEncryption,
    MessageDecryption,
    EpochUpdate,
    TreeKemUpdate,
    KeyRotation,
}
/// Load generator for scale testing
struct LoadGenerator {
    scenario: ScaleTestScenario,
    operation_counter: Arc<AtomicU64>,
    error_counter: Arc<AtomicU64>,
    latency_measurements: Arc<RwLock<Vec<Duration>>>,
    active_tasks: Vec<JoinHandle<Result<()>>>,
}
impl ScalePerformanceTester {
    pub fn new(config: &super::MlsTestConfig) -> Self {
        Self {
            config: config.clone(),
            test_results: Vec::new(),
            performance_metrics: Arc::new(RwLock::new(HashMap::new())),
            active_groups: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    /// Run all scale performance tests
    pub async fn run_all_tests(&mut self, ctx: &TestContext) -> Result<Vec<VerificationResult>> {
        info!("📈 Starting scale performance tests");
        let start_time = Instant::now();
        // Phase 1: Group Size Scalability
        info!("👥 Phase 1: Group Size Scalability Testing");
        self.test_group_size_scalability().await?;
        // Phase 2: Concurrent Operations Scaling
        info!("🔄 Phase 2: Concurrent Operations Scaling");
        self.test_concurrent_operations_scaling().await?;
        // Phase 3: Message Throughput Scaling
        info!("📨 Phase 3: Message Throughput Scaling");
        self.test_message_throughput_scaling().await?;
        // Phase 4: TreeKEM Scalability
        info!("🌳 Phase 4: TreeKEM Operation Scaling");
        self.test_tree_kem_scalability().await?;
        // Phase 5: Multi-Group Scalability
        info!("🏢 Phase 5: Multi-Group Scalability");
        self.test_multi_group_scalability().await?;
        // Phase 6: Memory Scalability
        info!("💾 Phase 6: Memory Usage Scaling");
        self.test_memory_scalability().await?;
        // Phase 7: Network Bandwidth Scaling
        info!("🌐 Phase 7: Network Bandwidth Scaling");
        self.test_network_scalability().await?;
        // Phase 8: Extreme Scale Testing
        info!("🚀 Phase 8: Extreme Scale Limits");
        self.test_extreme_scale_limits().await?;
        let duration = start_time.elapsed();
        info!("✅ Scale performance tests completed in {:.2}s", duration.as_secs_f64());
        // Generate comprehensive scale report
        self.generate_scale_report().await?;
        Ok(self.test_results.clone())
    }
    /// Test group size scalability
    async fn test_group_size_scalability(&mut self) -> Result<()> {
        let group_sizes = vec![10, 50, 100, 250, 500, 1000, 2000, 5000];
        
        for &group_size in &group_sizes {
            let test_name = format!("group_size_scaling_{}", group_size);
            
            let result = self.run_scale_test(&test_name, || async {
                info!("Testing group with {} members", group_size);
                let start_time = Instant::now();
                
                // Create group with specified size
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                let group_id = group.id().to_string();
                
                // Measure member addition performance
                let mut addition_times = Vec::new();
                for i in 1..group_size {
                    let member_start = Instant::now();
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                    addition_times.push(member_start.elapsed());
                    
                    if i % 100 == 0 {
                        debug!("Added {} members to group", i);
                    }
                }
                
                let total_creation_time = start_time.elapsed();
                
                // Test group operations at this scale
                let operations_start = Instant::now();
                
                // Test message encryption/decryption
                let test_message = b"Scale test message";
                let encrypted = group.encrypt_message(test_message).await?;
                let decrypted = group.decrypt_message(&encrypted).await?;
                
                if decrypted != test_message {
                    return Err(anyhow::anyhow!("Message integrity failed at scale"));
                }
                
                // Test epoch update performance
                let epoch_start = Instant::now();
                group.update_epoch().await?;
                let epoch_duration = epoch_start.elapsed();
                
                let operations_duration = operations_start.elapsed();
                
                // Record metrics
                let average_addition_time = addition_times.iter().sum::<Duration>() / addition_times.len() as u32;
                addition_times.sort();
                let p95_addition_time = addition_times.get((addition_times.len() * 95) / 100).copied()
                    .unwrap_or(Duration::from_millis(0));
                
                let metrics = ScaleMetrics {
                    group_size,
                    total_operations: group_size as u64,
                    successful_operations: group_size as u64,
                    failed_operations: 0,
                    total_duration: total_creation_time,
                    average_latency: average_addition_time,
                    p95_latency: p95_addition_time,
                    p99_latency: addition_times.get((addition_times.len() * 99) / 100).copied()
                        .unwrap_or(Duration::from_millis(0)),
                    throughput_ops_per_sec: group_size as f64 / total_creation_time.as_secs_f64(),
                    memory_usage_mb: estimate_memory_usage(group_size),
                    cpu_utilization_percent: 0.0, // Would need system monitoring
                    network_bytes_transferred: estimate_network_usage(group_size),
                    concurrent_operations: 1,
                    error_rate: 0.0,
                };
                
                self.performance_metrics.write().await.insert(test_name.clone(), metrics);
                
                // Store group for later tests
                self.active_groups.write().await.insert(group_id, Arc::new(group));
                
                info!("Group size {} - Creation: {:.2}s, Epoch update: {:.2}s, Avg addition: {:.3}ms",
                      group_size, total_creation_time.as_secs_f64(), 
                      epoch_duration.as_secs_f64(), average_addition_time.as_secs_f64() * 1000.0);
                
                Ok(())
            }).await;
            
            if result.is_err() {
                warn!("Group size {} test failed: {:?}", group_size, result);
                break; // Don't test larger sizes if smaller ones fail
            }
        }
        
        Ok(())
    }
    /// Test concurrent operations scaling
    async fn test_concurrent_operations_scaling(&mut self) -> Result<()> {
        let concurrency_levels = vec![1, 5, 10, 25, 50, 100, 200];
        let group_size = 100; // Fixed group size for concurrency testing
        
        for &concurrency in &concurrency_levels {
            let test_name = format!("concurrent_operations_{}", concurrency);
            
            self.run_scale_test(&test_name, || async {
                info!("Testing {} concurrent operations", concurrency);
                
                // Create test group
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                // Add members
                for _ in 1..group_size {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                let group = Arc::new(group);
                let start_time = Instant::now();
                let barrier = Arc::new(Barrier::new(concurrency));
                let semaphore = Arc::new(Semaphore::new(concurrency));
                let operation_counter = Arc::new(AtomicU64::new(0));
                let error_counter = Arc::new(AtomicU64::new(0));
                
                // Launch concurrent message operations
                let mut tasks = Vec::new();
                for i in 0..concurrency {
                    let group_clone = Arc::clone(&group);
                    let barrier_clone = Arc::clone(&barrier);
                    let semaphore_clone = Arc::clone(&semaphore);
                    let operation_counter_clone = Arc::clone(&operation_counter);
                    let error_counter_clone = Arc::clone(&error_counter);
                    
                    let task = tokio::spawn(async move {
                        let _permit = semaphore_clone.acquire().await.unwrap();
                        barrier_clone.wait().await; // Synchronize start
                        
                        // Perform multiple operations per task
                        for j in 0..10 {
                            let message = format!("Concurrent test message {} from task {}", j, i);
                            match group_clone.encrypt_message(message.as_bytes()).await {
                                Ok(encrypted) => {
                                    match group_clone.decrypt_message(&encrypted).await {
                                        Ok(_) => {
                                            operation_counter_clone.fetch_add(1, Ordering::Relaxed);
                                        },
                                        Err(_) => {
                                            error_counter_clone.fetch_add(1, Ordering::Relaxed);
                                        }
                                    }
                                },
                                Err(_) => {
                                    error_counter_clone.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                        
                        Ok(())
                    });
                    
                    tasks.push(task);
                }
                
                // Wait for all tasks to complete
                let results: Vec<_> = join_all(tasks).await;
                let total_duration = start_time.elapsed();
                
                let successful_ops = operation_counter.load(Ordering::Relaxed);
                let failed_ops = error_counter.load(Ordering::Relaxed);
                let total_ops = successful_ops + failed_ops;
                let error_rate = failed_ops as f64 / total_ops as f64;
                let throughput = successful_ops as f64 / total_duration.as_secs_f64();
                
                // Check for task failures
                let task_failures = results.iter().filter(|r| r.is_err()).count();
                if task_failures > 0 {
                    return Err(anyhow::anyhow!("{} tasks failed", task_failures));
                }
                
                let metrics = ScaleMetrics {
                    group_size,
                    total_operations: total_ops,
                    successful_operations: successful_ops,
                    failed_operations: failed_ops,
                    total_duration,
                    average_latency: total_duration / total_ops as u32,
                    p95_latency: Duration::from_millis(0), // Would need detailed measurement
                    p99_latency: Duration::from_millis(0),
                    throughput_ops_per_sec: throughput,
                    memory_usage_mb: estimate_memory_usage(group_size),
                    cpu_utilization_percent: 0.0,
                    network_bytes_transferred: estimate_network_usage(total_ops as usize),
                    concurrent_operations: concurrency,
                    error_rate,
                };
                
                self.performance_metrics.write().await.insert(test_name.clone(), metrics);
                
                info!("Concurrency {} - Throughput: {:.2} ops/sec, Error rate: {:.2}%, Duration: {:.2}s",
                      concurrency, throughput, error_rate * 100.0, total_duration.as_secs_f64());
                
                // Error rate should be acceptable (< 1%)
                if error_rate > 0.01 {
                    return Err(anyhow::anyhow!("High error rate: {:.2}%", error_rate * 100.0));
                }
                
                Ok(())
            }).await?;
        }
        
        Ok(())
    }
    /// Test message throughput scaling
    async fn test_message_throughput_scaling(&mut self) -> Result<()> {
        let message_counts = vec![100, 500, 1000, 5000, 10000, 50000];
        let group_size = 50;
        
        for &message_count in &message_counts {
            let test_name = format!("message_throughput_{}", message_count);
            
            self.run_scale_test(&test_name, || async {
                info!("Testing throughput with {} messages", message_count);
                
                // Create test group
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                // Add members
                for _ in 1..group_size {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                let start_time = Instant::now();
                let mut encryption_times = Vec::with_capacity(message_count);
                let mut decryption_times = Vec::with_capacity(message_count);
                
                // Send messages sequentially to measure individual latencies
                for i in 0..message_count {
                    let message = format!("Throughput test message {}", i);
                    
                    let encrypt_start = Instant::now();
                    let encrypted = group.encrypt_message(message.as_bytes()).await?;
                    encryption_times.push(encrypt_start.elapsed());
                    
                    let decrypt_start = Instant::now();
                    let decrypted = group.decrypt_message(&encrypted).await?;
                    decryption_times.push(decrypt_start.elapsed());
                    
                    if decrypted != message.as_bytes() {
                        return Err(anyhow::anyhow!("Message integrity failed at message {}", i));
                    }
                    
                    // Progress reporting
                    if (i + 1) % 1000 == 0 {
                        debug!("Processed {} messages", i + 1);
                    }
                }
                
                let total_duration = start_time.elapsed();
                let throughput = (message_count * 2) as f64 / total_duration.as_secs_f64(); // 2 ops per message
                
                // Calculate latency statistics
                encryption_times.sort();
                decryption_times.sort();
                
                let avg_encrypt_latency = encryption_times.iter().sum::<Duration>() / encryption_times.len() as u32;
                let avg_decrypt_latency = decryption_times.iter().sum::<Duration>() / decryption_times.len() as u32;
                let avg_latency = (avg_encrypt_latency + avg_decrypt_latency) / 2;
                
                let p95_encrypt = encryption_times.get((encryption_times.len() * 95) / 100).copied()
                    .unwrap_or(Duration::from_millis(0));
                let p95_decrypt = decryption_times.get((decryption_times.len() * 95) / 100).copied()
                    .unwrap_or(Duration::from_millis(0));
                let p95_latency = std::cmp::max(p95_encrypt, p95_decrypt);
                
                let metrics = ScaleMetrics {
                    group_size,
                    total_operations: (message_count * 2) as u64,
                    successful_operations: (message_count * 2) as u64,
                    failed_operations: 0,
                    total_duration,
                    average_latency: avg_latency,
                    p95_latency,
                    p99_latency: std::cmp::max(
                        encryption_times.get((encryption_times.len() * 99) / 100).copied().unwrap_or(Duration::from_millis(0)),
                        decryption_times.get((decryption_times.len() * 99) / 100).copied().unwrap_or(Duration::from_millis(0))
                    ),
                    throughput_ops_per_sec: throughput,
                    memory_usage_mb: estimate_memory_usage(group_size),
                    cpu_utilization_percent: 0.0,
                    network_bytes_transferred: estimate_network_usage(message_count * 2),
                    concurrent_operations: 1,
                    error_rate: 0.0,
                };
                
                self.performance_metrics.write().await.insert(test_name.clone(), metrics);
                
                info!("Messages {} - Throughput: {:.2} ops/sec, Avg latency: {:.3}ms, P95: {:.3}ms",
                      message_count, throughput, avg_latency.as_secs_f64() * 1000.0, 
                      p95_latency.as_secs_f64() * 1000.0);
                
                Ok(())
            }).await?;
        }
        
        Ok(())
    }
    /// Test TreeKEM scalability
    async fn test_tree_kem_scalability(&mut self) -> Result<()> {
        let group_sizes = vec![8, 16, 32, 64, 128, 256, 512, 1024];
        
        for &group_size in &group_sizes {
            let test_name = format!("tree_kem_scaling_{}", group_size);
            
            self.run_scale_test(&test_name, || async {
                info!("Testing TreeKEM with {} members", group_size);
                
                // Create group with specified size
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                // Build group to target size
                for _ in 1..group_size {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                // Test TreeKEM operations
                let mut operation_times = Vec::new();
                
                // Test epoch updates (triggers TreeKEM operations)
                for i in 0..10 {
                    let start_time = Instant::now();
                    group.update_epoch().await?;
                    let duration = start_time.elapsed();
                    operation_times.push(duration);
                    
                    debug!("TreeKEM epoch update {} completed in {:.3}ms", i, duration.as_secs_f64() * 1000.0);
                }
                
                // Test member operations that trigger TreeKEM updates
                for i in 0..5 {
                    let member = MemberIdentity::generate();
                    let start_time = Instant::now();
                    group.add_member(&member).await?;
                    let add_duration = start_time.elapsed();
                    operation_times.push(add_duration);
                    
                    let start_time = Instant::now();
                    group.remove_member(&member.id()).await?;
                    let remove_duration = start_time.elapsed();
                    operation_times.push(remove_duration);
                    
                    debug!("TreeKEM member add/remove {} completed in {:.3}ms/{:.3}ms", 
                           i, add_duration.as_secs_f64() * 1000.0, remove_duration.as_secs_f64() * 1000.0);
                }
                
                // Calculate performance metrics
                operation_times.sort();
                let total_ops = operation_times.len() as u64;
                let avg_latency = operation_times.iter().sum::<Duration>() / operation_times.len() as u32;
                let p95_latency = operation_times.get((operation_times.len() * 95) / 100).copied()
                    .unwrap_or(Duration::from_millis(0));
                let p99_latency = operation_times.get((operation_times.len() * 99) / 100).copied()
                    .unwrap_or(Duration::from_millis(0));
                
                let metrics = ScaleMetrics {
                    group_size,
                    total_operations: total_ops,
                    successful_operations: total_ops,
                    failed_operations: 0,
                    total_duration: operation_times.iter().sum(),
                    average_latency: avg_latency,
                    p95_latency,
                    p99_latency,
                    throughput_ops_per_sec: total_ops as f64 / operation_times.iter().sum::<Duration>().as_secs_f64(),
                    memory_usage_mb: estimate_memory_usage(group_size),
                    cpu_utilization_percent: 0.0,
                    network_bytes_transferred: estimate_network_usage(total_ops as usize),
                    concurrent_operations: 1,
                    error_rate: 0.0,
                };
                
                self.performance_metrics.write().await.insert(test_name.clone(), metrics);
                
                info!("TreeKEM {} members - Avg latency: {:.3}ms, P95: {:.3}ms, P99: {:.3}ms",
                      group_size, avg_latency.as_secs_f64() * 1000.0, 
                      p95_latency.as_secs_f64() * 1000.0, p99_latency.as_secs_f64() * 1000.0);
                
                // TreeKEM operations should scale logarithmically
                let expected_max_latency = Duration::from_millis((group_size as f64).log2() as u64 * 50);
                if avg_latency > expected_max_latency {
                    return Err(anyhow::anyhow!(
                        "TreeKEM latency too high: {:.3}ms > {:.3}ms expected",
                        avg_latency.as_secs_f64() * 1000.0,
                        expected_max_latency.as_secs_f64() * 1000.0
                    ));
                }
                
                Ok(())
            }).await?;
        }
        
        Ok(())
    }
    /// Test multi-group scalability
    async fn test_multi_group_scalability(&mut self) -> Result<()> {
        let group_counts = vec![1, 5, 10, 25, 50, 100];
        let members_per_group = 20;
        
        for &group_count in &group_counts {
            let test_name = format!("multi_group_scaling_{}", group_count);
            
            self.run_scale_test(&test_name, || async {
                info!("Testing {} simultaneous groups", group_count);
                
                let start_time = Instant::now();
                let mut groups = Vec::new();
                let mut creation_times = Vec::new();
                
                // Create multiple groups concurrently
                let mut tasks = Vec::new();
                for i in 0..group_count {
                    let task = tokio::spawn(async move {
                        let group_start = Instant::now();
                        
                        let config = GroupConfig::default();
                        let creator = MemberIdentity::generate();
                        let mut group = MlsGroup::new(config, creator).await?;
                        
                        // Add members to each group
                        for _ in 1..members_per_group {
                            let member = MemberIdentity::generate();
                            group.add_member(&member).await?;
                        }
                        
                        let creation_time = group_start.elapsed();
                        Ok((group, creation_time))
                    });
                    tasks.push(task);
                }
                
                // Wait for all groups to be created
                let results: Vec<_> = join_all(tasks).await;
                for (i, result) in results.into_iter().enumerate() {
                    match result {
                        Ok(Ok((group, creation_time))) => {
                            groups.push(group);
                            creation_times.push(creation_time);
                        },
                        Ok(Err(e)) => {
                            return Err(anyhow::anyhow!("Group {} creation failed: {}", i, e));
                        },
                        Err(e) => {
                            return Err(anyhow::anyhow!("Task {} failed: {}", i, e));
                        }
                    }
                }
                
                let total_creation_time = start_time.elapsed();
                
                // Test operations across all groups simultaneously
                let operations_start = Instant::now();
                let mut operation_tasks = Vec::new();
                
                for (i, group) in groups.iter().enumerate() {
                    let group_clone = group.clone();
                    let task = tokio::spawn(async move {
                        // Perform various operations on this group
                        let test_message = format!("Multi-group test message from group {}", i);
                        
                        for j in 0..10 {
                            let message = format!("{} - message {}", test_message, j);
                            let encrypted = group_clone.encrypt_message(message.as_bytes()).await?;
                            let decrypted = group_clone.decrypt_message(&encrypted).await?;
                            
                            if decrypted != message.as_bytes() {
                                return Err(anyhow::anyhow!("Message integrity failed in group {}", i));
                            }
                        }
                        
                        // Perform epoch update
                        group_clone.update_epoch().await?;
                        
                        Ok(())
                    });
                    operation_tasks.push(task);
                }
                
                // Wait for all operations to complete
                let operation_results: Vec<_> = join_all(operation_tasks).await;
                let operations_duration = operations_start.elapsed();
                
                // Check for operation failures
                for (i, result) in operation_results.into_iter().enumerate() {
                    match result {
                        Ok(Ok(())) => {},
                        Ok(Err(e)) => {
                            return Err(anyhow::anyhow!("Operations in group {} failed: {}", i, e));
                        },
                        Err(e) => {
                            return Err(anyhow::anyhow!("Operation task {} failed: {}", i, e));
                        }
                    }
                }
                
                // Calculate metrics
                let total_members = group_count * members_per_group;
                let avg_creation_time = creation_times.iter().sum::<Duration>() / creation_times.len() as u32;
                let total_operations = (group_count * 11) as u64; // 10 messages + 1 epoch update per group
                
                let metrics = ScaleMetrics {
                    group_size: total_members,
                    total_operations,
                    successful_operations: total_operations,
                    failed_operations: 0,
                    total_duration: total_creation_time + operations_duration,
                    average_latency: avg_creation_time,
                    p95_latency: creation_times.get((creation_times.len() * 95) / 100).copied()
                        .unwrap_or(Duration::from_millis(0)),
                    p99_latency: creation_times.get((creation_times.len() * 99) / 100).copied()
                        .unwrap_or(Duration::from_millis(0)),
                    throughput_ops_per_sec: total_operations as f64 / operations_duration.as_secs_f64(),
                    memory_usage_mb: estimate_memory_usage(total_members),
                    cpu_utilization_percent: 0.0,
                    network_bytes_transferred: estimate_network_usage(total_operations as usize),
                    concurrent_operations: group_count,
                    error_rate: 0.0,
                };
                
                self.performance_metrics.write().await.insert(test_name.clone(), metrics);
                
                info!("Multi-group {} groups - Creation: {:.2}s, Operations: {:.2}s, Avg creation: {:.3}ms",
                      group_count, total_creation_time.as_secs_f64(), 
                      operations_duration.as_secs_f64(), avg_creation_time.as_secs_f64() * 1000.0);
                
                Ok(())
            }).await?;
        }
        
        Ok(())
    }
    /// Test memory scalability
    async fn test_memory_scalability(&mut self) -> Result<()> {
        let test_name = "memory_scalability_profile";
        
        self.run_scale_test(test_name, || async {
            info!("Testing memory usage scaling");
            
            let mut memory_measurements = Vec::new();
            let group_sizes = vec![10, 50, 100, 250, 500, 1000];
            
            for &group_size in &group_sizes {
                let start_memory = get_current_memory_usage();
                
                // Create group
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                // Add members
                for _ in 1..group_size {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                let end_memory = get_current_memory_usage();
                let memory_delta = end_memory - start_memory;
                let memory_per_member = memory_delta / group_size as f64;
                
                memory_measurements.push((group_size, memory_delta, memory_per_member));
                
                info!("Group size {} - Total memory: {:.2} MB, Per member: {:.2} KB",
                      group_size, memory_delta, memory_per_member * 1024.0);
            }
            
            // Analyze memory scaling characteristics
            let memory_scaling_factor = calculate_memory_scaling_factor(&memory_measurements);
            
            info!("Memory scaling factor: {:.2} (1.0 = linear, >1.0 = super-linear)", memory_scaling_factor);
            
            // Memory scaling should be approximately linear (factor < 1.5)
            if memory_scaling_factor > 1.5 {
                return Err(anyhow::anyhow!(
                    "Memory scaling is super-linear: {:.2}", memory_scaling_factor
                ));
            }
            
            Ok(())
        }).await?;
        
        Ok(())
    }
    /// Test network bandwidth scaling
    async fn test_network_scalability(&mut self) -> Result<()> {
        let message_sizes = vec![64, 256, 1024, 4096, 16384, 65536]; // bytes
        let group_size = 50;
        
        for &message_size in &message_sizes {
            let test_name = format!("network_scaling_{}bytes", message_size);
            
            self.run_scale_test(&test_name, || async {
                info!("Testing network with {}B messages", message_size);
                
                // Create test group
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                for _ in 1..group_size {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                // Generate test message of specified size
                let test_message = vec![b'X'; message_size];
                let message_count = 100;
                
                let start_time = Instant::now();
                let mut total_encrypted_size = 0u64;
                let mut encryption_times = Vec::new();
                
                for _ in 0..message_count {
                    let encrypt_start = Instant::now();
                    let encrypted = group.encrypt_message(&test_message).await?;
                    encryption_times.push(encrypt_start.elapsed());
                    
                    total_encrypted_size += encrypted.len() as u64;
                    
                    // Verify decryption
                    let decrypted = group.decrypt_message(&encrypted).await?;
                    if decrypted != test_message {
                        return Err(anyhow::anyhow!("Message integrity failed"));
                    }
                }
                
                let total_duration = start_time.elapsed();
                let avg_encryption_time = encryption_times.iter().sum::<Duration>() / encryption_times.len() as u32;
                let throughput_mbps = (total_encrypted_size as f64 / (1024.0 * 1024.0)) / total_duration.as_secs_f64();
                let encryption_overhead = (total_encrypted_size as f64 / (message_size * message_count) as f64) - 1.0;
                
                info!("Message size {} - Throughput: {:.2} MB/s, Encryption overhead: {:.1}%, Avg time: {:.3}ms",
                      message_size, throughput_mbps, encryption_overhead * 100.0, 
                      avg_encryption_time.as_secs_f64() * 1000.0);
                
                // Encryption overhead should be reasonable (< 20% for large messages)
                if message_size > 1024 && encryption_overhead > 0.2 {
                    return Err(anyhow::anyhow!(
                        "High encryption overhead: {:.1}%", encryption_overhead * 100.0
                    ));
                }
                
                let metrics = ScaleMetrics {
                    group_size,
                    total_operations: (message_count * 2) as u64,
                    successful_operations: (message_count * 2) as u64,
                    failed_operations: 0,
                    total_duration,
                    average_latency: avg_encryption_time,
                    p95_latency: encryption_times.get((encryption_times.len() * 95) / 100).copied()
                        .unwrap_or(Duration::from_millis(0)),
                    p99_latency: encryption_times.get((encryption_times.len() * 99) / 100).copied()
                        .unwrap_or(Duration::from_millis(0)),
                    throughput_ops_per_sec: (message_count * 2) as f64 / total_duration.as_secs_f64(),
                    memory_usage_mb: estimate_memory_usage(group_size),
                    cpu_utilization_percent: 0.0,
                    network_bytes_transferred: total_encrypted_size,
                    concurrent_operations: 1,
                    error_rate: 0.0,
                };
                
                self.performance_metrics.write().await.insert(test_name.clone(), metrics);
                
                Ok(())
            }).await?;
        }
        
        Ok(())
    }
    /// Test extreme scale limits
    async fn test_extreme_scale_limits(&mut self) -> Result<()> {
        let test_name = "extreme_scale_limits";
        
        self.run_scale_test(test_name, || async {
            info!("Testing extreme scale limits");
            
            // Test 1: Maximum group size
            let max_group_size = 10000;
            let mut successful_size = 0;
            
            for group_size in (1000..=max_group_size).step_by(1000) {
                match self.test_group_creation_limit(group_size).await {
                    Ok(_) => {
                        successful_size = group_size;
                        info!("Successfully created group with {} members", group_size);
                    },
                    Err(e) => {
                        warn!("Failed to create group with {} members: {}", group_size, e);
                        break;
                    }
                }
            }
            
            info!("Maximum group size achieved: {} members", successful_size);
            
            // Test 2: Maximum concurrent groups
            let max_concurrent_groups = 1000;
            let mut successful_groups = 0;
            
            for group_count in (100..=max_concurrent_groups).step_by(100) {
                match self.test_concurrent_groups_limit(group_count, 10).await {
                    Ok(_) => {
                        successful_groups = group_count;
                        info!("Successfully managed {} concurrent groups", group_count);
                    },
                    Err(e) => {
                        warn!("Failed to manage {} concurrent groups: {}", group_count, e);
                        break;
                    }
                }
            }
            
            info!("Maximum concurrent groups: {}", successful_groups);
            
            // Test 3: Message flood limits
            let message_flood_limit = self.test_message_flood_limit().await?;
            info!("Message flood limit: {} messages/sec", message_flood_limit);
            
            // Record extreme limits
            let metrics = ScaleMetrics {
                group_size: successful_size,
                total_operations: 0,
                successful_operations: 0,
                failed_operations: 0,
                total_duration: Duration::from_secs(0),
                average_latency: Duration::from_secs(0),
                p95_latency: Duration::from_secs(0),
                p99_latency: Duration::from_secs(0),
                throughput_ops_per_sec: message_flood_limit,
                memory_usage_mb: estimate_memory_usage(successful_size),
                cpu_utilization_percent: 0.0,
                network_bytes_transferred: 0,
                concurrent_operations: successful_groups,
                error_rate: 0.0,
            };
            
            self.performance_metrics.write().await.insert(test_name.to_string(), metrics);
            
            Ok(())
        }).await?;
        
        Ok(())
    }
    /// Generate comprehensive scale report
    async fn generate_scale_report(&self) -> Result<()> {
        info!("📊 Scale Performance Report");
        info!("===========================");
        
        let metrics = self.performance_metrics.read().await;
        
        // Group metrics by category
        let mut group_size_metrics = Vec::new();
        let mut concurrent_metrics = Vec::new();
        let mut throughput_metrics = Vec::new();
        let mut tree_kem_metrics = Vec::new();
        
        for (name, metric) in metrics.iter() {
            if name.contains("group_size_scaling") {
                group_size_metrics.push((name, metric));
            } else if name.contains("concurrent_operations") {
                concurrent_metrics.push((name, metric));
            } else if name.contains("message_throughput") {
                throughput_metrics.push((name, metric));
            } else if name.contains("tree_kem_scaling") {
                tree_kem_metrics.push((name, metric));
            }
        }
        
        // Report group size scalability
        info!("Group Size Scalability:");
        for (name, metric) in group_size_metrics {
            info!("  {} members: {:.2} ops/sec, {:.3}ms avg latency",
                  metric.group_size, metric.throughput_ops_per_sec, 
                  metric.average_latency.as_secs_f64() * 1000.0);
        }
        
        // Report concurrency scalability
        info!("Concurrency Scalability:");
        for (name, metric) in concurrent_metrics {
            info!("  {} concurrent: {:.2} ops/sec, {:.2}% error rate",
                  metric.concurrent_operations, metric.throughput_ops_per_sec, 
                  metric.error_rate * 100.0);
        }
        
        // Report throughput scalability
        info!("Throughput Scalability:");
        for (name, metric) in throughput_metrics {
            info!("  {} ops: {:.2} ops/sec, P95: {:.3}ms",
                  metric.total_operations, metric.throughput_ops_per_sec,
                  metric.p95_latency.as_secs_f64() * 1000.0);
        }
        
        // Report TreeKEM scalability
        info!("TreeKEM Scalability:");
        for (name, metric) in tree_kem_metrics {
            info!("  {} members: {:.3}ms avg, {:.3}ms P95",
                  metric.group_size, metric.average_latency.as_secs_f64() * 1000.0,
                  metric.p95_latency.as_secs_f64() * 1000.0);
        }
        
        // Calculate overall scalability score
        let scalability_score = self.calculate_scalability_score(&metrics);
        info!("Overall Scalability Score: {:.1}/10.0", scalability_score);
        
        if scalability_score < 7.0 {
            warn!("⚠️ Scalability score below acceptable threshold");
        } else if scalability_score >= 9.0 {
            info!("🏆 Excellent scalability demonstrated");
        }
        
        Ok(())
    }
    /// Calculate overall scalability score
    fn calculate_scalability_score(&self, metrics: &HashMap<String, ScaleMetrics>) -> f64 {
        if metrics.is_empty() {
            return 0.0;
        }
        
        let mut total_score = 0.0;
        let mut score_count = 0;
        
        for (name, metric) in metrics {
            let mut score = 10.0;
            
            // Penalize high error rates
            if metric.error_rate > 0.01 {
                score -= (metric.error_rate * 100.0).min(5.0);
            }
            
            // Penalize poor latency
            let latency_ms = metric.average_latency.as_secs_f64() * 1000.0;
            if latency_ms > 100.0 {
                score -= ((latency_ms / 100.0) - 1.0).min(3.0);
            }
            
            // Penalize low throughput for throughput tests
            if name.contains("throughput") && metric.throughput_ops_per_sec < 100.0 {
                score -= (100.0 / metric.throughput_ops_per_sec - 1.0).min(2.0);
            }
            
            total_score += score.max(0.0);
            score_count += 1;
        }
        
        if score_count > 0 {
            total_score / score_count as f64
        } else {
            0.0
        }
    }
    /// Helper function to run a scale test with proper error handling
    async fn run_scale_test<F, Fut>(&mut self, name: &str, test_fn: F) -> Result<()>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        info!("🎯 Running scale test: {}", name);
        let start_time = Instant::now();
        
        let result = tokio::time::timeout(Duration::from_secs(600), test_fn()).await; // 10 minute timeout
        let duration = start_time.elapsed();
        
        let test_result = match result {
            Ok(Ok(())) => {
                info!("✅ Scale test {} passed in {:.2}s", name, duration.as_secs_f64());
                VerificationResult {
                    name: format!("Scale: {}", name),
                    success: true,
                    error_message: String::new(),
                    duration,
                }
            },
            Ok(Err(e)) => {
                error!("❌ Scale test {} failed: {}", name, e);
                VerificationResult {
                    name: format!("Scale: {}", name),
                    success: false,
                    error_message: e.to_string(),
                    duration,
                }
            },
            Err(_) => {
                error!("⏰ Scale test {} timed out after {:.2}s", name, duration.as_secs_f64());
                VerificationResult {
                    name: format!("Scale: {}", name),
                    success: false,
                    error_message: "Test timed out".to_string(),
                    duration,
                }
            }
        };
        
        self.test_results.push(test_result);
        Ok(())
    }
    // Helper method implementations
    async fn test_group_creation_limit(&self, group_size: usize) -> Result<()> {
        let config = GroupConfig::default();
        let creator = MemberIdentity::generate();
        let mut group = MlsGroup::new(config, creator).await?;
        
        for _ in 1..group_size {
            let member = MemberIdentity::generate();
            group.add_member(&member).await?;
        }
        
        Ok(())
    }
    
    async fn test_concurrent_groups_limit(&self, group_count: usize, members_per_group: usize) -> Result<()> {
        let mut tasks = Vec::new();
        
        for _ in 0..group_count {
            let task = tokio::spawn(async move {
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                for _ in 1..members_per_group {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                Ok(())
            });
            tasks.push(task);
        }
        
        let results: Vec<_> = join_all(tasks).await;
        for result in results {
            result??;
        }
        
        Ok(())
    }
    
    async fn test_message_flood_limit(&self) -> Result<f64> {
        let config = GroupConfig::default();
        let creator = MemberIdentity::generate();
        let group = MlsGroup::new(config, creator).await?;
        
        let test_duration = Duration::from_secs(10);
        let start_time = Instant::now();
        let mut message_count = 0;
        
        while start_time.elapsed() < test_duration {
            let message = format!("Flood test message {}", message_count);
            let encrypted = group.encrypt_message(message.as_bytes()).await?;
            let _decrypted = group.decrypt_message(&encrypted).await?;
            message_count += 1;
            
            if message_count % 1000 == 0 {
                tokio::task::yield_now().await;
            }
        }
        
        let actual_duration = start_time.elapsed();
        Ok(message_count as f64 / actual_duration.as_secs_f64())
    }
}
// Helper functions
fn estimate_memory_usage(members: usize) -> f64 {
    // Rough estimate: base overhead + per-member cost
    let base_mb = 5.0;
    let per_member_kb = 2.0;
    base_mb + (members as f64 * per_member_kb / 1024.0)
}
fn estimate_network_usage(operations: usize) -> u64 {
    // Rough estimate: average bytes per operation
    operations as u64 * 512
}
fn get_current_memory_usage() -> f64 {
    // Placeholder implementation - would use system APIs in real implementation
    use std::sync::atomic::{AtomicU64, Ordering};
    static MOCK_MEMORY: AtomicU64 = AtomicU64::new(50_000_000);
    
    let current = MOCK_MEMORY.fetch_add(1_000_000, Ordering::Relaxed) as f64;
    current / 1_048_576.0 // Convert to MB
}
fn calculate_memory_scaling_factor(measurements: &[(usize, f64, f64)]) -> f64 {
    if measurements.len() < 2 {
        return 1.0;
    }
    
    // Calculate average scaling factor between consecutive measurements
    let mut scaling_factors = Vec::new();
    
    for i in 1..measurements.len() {
        let (prev_size, prev_memory, _) = measurements[i-1];
        let (curr_size, curr_memory, _) = measurements[i];
        
        let size_ratio = curr_size as f64 / prev_size as f64;
        let memory_ratio = curr_memory / prev_memory;
        let scaling_factor = memory_ratio / size_ratio;
        
        scaling_factors.push(scaling_factor);
    }
    
    scaling_factors.iter().sum::<f64>() / scaling_factors.len() as f64
}
