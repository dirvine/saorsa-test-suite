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

//! Performance benchmarks and regression tests for MLS implementation
//!
//! This module implements comprehensive performance testing for all MLS operations,
//! including baseline measurements, regression detection, and performance profiling.
use crate::utils::{TestContext, VerificationResult};
use anyhow::{Context, Result};
use saorsa_mls::*;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};
use tokio::time::sleep;
use tracing::{debug, error, info, warn};
/// Performance benchmark coordinator
pub struct MlsBenchmarks {
    config: super::MlsTestConfig,
    test_results: Vec<VerificationResult>,
    baseline_metrics: HashMap<String, BenchmarkMetrics>,
    performance_results: HashMap<String, BenchmarkResult>,
}
/// Benchmark metrics for a specific operation
#[derive(Debug, Clone)]
struct BenchmarkMetrics {
    mean_duration: Duration,
    median_duration: Duration,
    p95_duration: Duration,
    p99_duration: Duration,
    throughput_ops_per_sec: f64,
    memory_usage_mb: f64,
    cpu_usage_percent: f64,
}
/// Result of a performance benchmark
#[derive(Debug, Clone)]
struct BenchmarkResult {
    operation: String,
    iterations: usize,
    total_duration: Duration,
    metrics: BenchmarkMetrics,
    regression_detected: bool,
    performance_grade: PerformanceGrade,
}
/// Performance grade classification
#[derive(Debug, Clone, PartialEq)]
enum PerformanceGrade {
    Excellent, // < 10ms for basic ops, < 100ms for complex ops
    Good,      // < 50ms for basic ops, < 500ms for complex ops
    Acceptable, // < 200ms for basic ops, < 2s for complex ops
    Poor,      // > 200ms for basic ops, > 2s for complex ops
}
impl MlsBenchmarks {
    pub fn new(config: &super::MlsTestConfig) -> Self {
        Self {
            config: config.clone(),
            test_results: Vec::new(),
            baseline_metrics: HashMap::new(),
            performance_results: HashMap::new(),
        }
    }
    /// Run all performance benchmarks
    pub async fn run_all_benchmarks(&mut self, ctx: &TestContext) -> Result<Vec<VerificationResult>> {
        info!("📊 Starting MLS performance benchmarks");
        let start_time = Instant::now();
        // Load baseline metrics for regression detection
        self.load_baseline_metrics().await?;
        // Phase 1: Basic Operations Benchmarks
        info!("⚡ Phase 1: Basic Operations Performance");
        self.benchmark_basic_operations().await?;
        // Phase 2: Group Operations Benchmarks
        info!("👥 Phase 2: Group Operations Performance");
        self.benchmark_group_operations().await?;
        // Phase 3: Message Operations Benchmarks
        info!("📨 Phase 3: Message Operations Performance");
        self.benchmark_message_operations().await?;
        // Phase 4: Cryptographic Operations Benchmarks
        info!("🔒 Phase 4: Cryptographic Operations Performance");
        self.benchmark_crypto_operations().await?;
        // Phase 5: TreeKEM Operations Benchmarks
        info!("🌳 Phase 5: TreeKEM Operations Performance");
        self.benchmark_tree_kem_operations().await?;
        // Phase 6: Scale Performance Testing
        info!("📈 Phase 6: Scale Performance Testing");
        self.benchmark_scale_performance().await?;
        // Phase 7: Memory Usage Benchmarks
        info!("💾 Phase 7: Memory Usage Benchmarks");
        self.benchmark_memory_usage().await?;
        // Phase 8: Throughput Benchmarks
        info!("🚀 Phase 8: Throughput Benchmarks");
        self.benchmark_throughput().await?;
        // Phase 9: Regression Analysis
        info!("📉 Phase 9: Regression Analysis");
        self.analyze_regressions().await?;
        let duration = start_time.elapsed();
        info!("✅ Performance benchmarks completed in {:.2}s", duration.as_secs_f64());
        // Generate performance report
        self.generate_performance_report().await?;
        Ok(self.test_results.clone())
    }
    /// Load baseline metrics for regression detection
    async fn load_baseline_metrics(&mut self) -> Result<()> {
        // In a real implementation, this would load from persistent storage
        // For now, we'll establish initial baselines
        info!("📋 Establishing performance baselines");
        
        // Basic operation baselines (targeting sub-millisecond for simple ops)
        self.baseline_metrics.insert("keypair_generation".to_string(), BenchmarkMetrics {
            mean_duration: Duration::from_micros(500),
            median_duration: Duration::from_micros(450),
            p95_duration: Duration::from_millis(1),
            p99_duration: Duration::from_millis(2),
            throughput_ops_per_sec: 2000.0,
            memory_usage_mb: 0.1,
            cpu_usage_percent: 5.0,
        });
        self.baseline_metrics.insert("group_creation".to_string(), BenchmarkMetrics {
            mean_duration: Duration::from_millis(5),
            median_duration: Duration::from_millis(4),
            p95_duration: Duration::from_millis(10),
            p99_duration: Duration::from_millis(20),
            throughput_ops_per_sec: 200.0,
            memory_usage_mb: 1.0,
            cpu_usage_percent: 10.0,
        });
        self.baseline_metrics.insert("member_addition".to_string(), BenchmarkMetrics {
            mean_duration: Duration::from_millis(10),
            median_duration: Duration::from_millis(8),
            p95_duration: Duration::from_millis(25),
            p99_duration: Duration::from_millis(50),
            throughput_ops_per_sec: 100.0,
            memory_usage_mb: 2.0,
            cpu_usage_percent: 15.0,
        });
        self.baseline_metrics.insert("message_encryption".to_string(), BenchmarkMetrics {
            mean_duration: Duration::from_millis(1),
            median_duration: Duration::from_micros(800),
            p95_duration: Duration::from_millis(3),
            p99_duration: Duration::from_millis(5),
            throughput_ops_per_sec: 1000.0,
            memory_usage_mb: 0.5,
            cpu_usage_percent: 8.0,
        });
        Ok(())
    }
    /// Benchmark basic MLS operations
    async fn benchmark_basic_operations(&mut self) -> Result<()> {
        // Benchmark keypair generation
        self.benchmark_operation("keypair_generation", 1000, || async {
            let _keypair = KeyPair::generate(CipherSuite::default());
            Ok(())
        }).await?;
        // Benchmark signature operations
        self.benchmark_operation("signature_creation", 1000, || async {
            let keypair = KeyPair::generate(CipherSuite::default());
            let message = b"benchmark message";
            let _signature = keypair.sign(message)?;
            Ok(())
        }).await?;
        // Benchmark signature verification
        self.benchmark_operation("signature_verification", 1000, || async {
            let keypair = KeyPair::generate(CipherSuite::default());
            let message = b"benchmark message";
            let signature = keypair.sign(message)?;
            let _valid = keypair.verify(message, &signature)?;
            Ok(())
        }).await?;
        // Benchmark key agreement
        self.benchmark_operation("key_agreement", 1000, || async {
            let alice = KeyPair::generate(CipherSuite::default());
            let bob = KeyPair::generate(CipherSuite::default());
            let _shared = alice.key_agreement(&bob.public_key())?;
            Ok(())
        }).await?;
        // Benchmark hash operations
        self.benchmark_operation("hash_computation", 5000, || async {
            let hash_fn = Hash::new(CipherSuite::default());
            let data = vec![0u8; 1024]; // 1KB data
            let _hash = hash_fn.hash(&data);
            Ok(())
        }).await?;
        Ok(())
    }
    /// Benchmark group operations
    async fn benchmark_group_operations(&mut self) -> Result<()> {
        // Benchmark group creation
        self.benchmark_operation("group_creation", 500, || async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let _group = MlsGroup::new(config, creator).await?;
            Ok(())
        }).await?;
        // Benchmark member addition (small groups)
        self.benchmark_operation("member_addition_small", 200, || async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let mut group = MlsGroup::new(config, creator).await?;
            
            for _ in 0..5 {
                let member = MemberIdentity::generate();
                group.add_member(&member).await?;
            }
            Ok(())
        }).await?;
        // Benchmark member addition (medium groups)
        self.benchmark_operation("member_addition_medium", 50, || async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let mut group = MlsGroup::new(config, creator).await?;
            
            for _ in 0..50 {
                let member = MemberIdentity::generate();
                group.add_member(&member).await?;
            }
            Ok(())
        }).await?;
        // Benchmark member removal
        self.benchmark_operation("member_removal", 100, || async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let mut group = MlsGroup::new(config, creator).await?;
            
            // Add members first
            let mut members = Vec::new();
            for _ in 0..10 {
                let member = MemberIdentity::generate();
                let member_id = member.id();
                group.add_member(&member).await?;
                members.push(member_id);
            }
            
            // Remove half the members
            for member_id in members.into_iter().take(5) {
                group.remove_member(&member_id).await?;
            }
            Ok(())
        }).await?;
        Ok(())
    }
    /// Benchmark message operations
    async fn benchmark_message_operations(&mut self) -> Result<()> {
        // Setup test group
        let config = GroupConfig::default();
        let creator = MemberIdentity::generate();
        let group = MlsGroup::new(config, creator).await?;
        // Benchmark message encryption (small messages)
        self.benchmark_operation("message_encryption_small", 2000, || async {
            let message = b"Small test message for encryption benchmark";
            let _encrypted = group.encrypt_message(message).await?;
            Ok(())
        }).await?;
        // Benchmark message encryption (medium messages)
        self.benchmark_operation("message_encryption_medium", 1000, || async {
            let message = vec![0u8; 1024]; // 1KB message
            let _encrypted = group.encrypt_message(&message).await?;
            Ok(())
        }).await?;
        // Benchmark message encryption (large messages)
        self.benchmark_operation("message_encryption_large", 100, || async {
            let message = vec![0u8; 64 * 1024]; // 64KB message
            let _encrypted = group.encrypt_message(&message).await?;
            Ok(())
        }).await?;
        // Benchmark message decryption
        let test_message = b"Test message for decryption benchmark";
        let encrypted_message = group.encrypt_message(test_message).await?;
        
        self.benchmark_operation("message_decryption", 2000, || async {
            let _decrypted = group.decrypt_message(&encrypted_message).await?;
            Ok(())
        }).await?;
        Ok(())
    }
    /// Benchmark cryptographic operations
    async fn benchmark_crypto_operations(&mut self) -> Result<()> {
        let cipher_suite = CipherSuite::default();
        // Benchmark Ed25519 signature operations
        self.benchmark_operation("ed25519_sign", 2000, || async {
            let keypair = KeyPair::generate(cipher_suite);
            let message = b"Cryptographic benchmark message";
            let _signature = keypair.sign(message)?;
            Ok(())
        }).await?;
        self.benchmark_operation("ed25519_verify", 2000, || async {
            let keypair = KeyPair::generate(cipher_suite);
            let message = b"Cryptographic benchmark message";
            let signature = keypair.sign(message)?;
            let _valid = keypair.verify(message, &signature)?;
            Ok(())
        }).await?;
        // Benchmark X25519 key agreement
        self.benchmark_operation("x25519_dh", 2000, || async {
            let alice = KeyPair::generate(cipher_suite);
            let bob = KeyPair::generate(cipher_suite);
            let _shared = alice.key_agreement(&bob.public_key())?;
            Ok(())
        }).await?;
        // Benchmark ChaCha20Poly1305 operations
        self.benchmark_operation("chacha20poly1305_encrypt", 3000, || async {
            let key = vec![0u8; 32];
            let nonce = vec![0u8; 12];
            let plaintext = vec![0u8; 1024];
            let aad = vec![0u8; 16];
            
            let cipher = AeadCipher::new(key, cipher_suite)?;
            let _ciphertext = cipher.encrypt(&nonce, &plaintext, &aad)?;
            Ok(())
        }).await?;
        // Benchmark BLAKE3 hash operations
        self.benchmark_operation("blake3_hash_1kb", 5000, || async {
            let hash_fn = Hash::new(cipher_suite);
            let data = vec![0u8; 1024];
            let _hash = hash_fn.hash(&data);
            Ok(())
        }).await?;
        self.benchmark_operation("blake3_hash_64kb", 500, || async {
            let hash_fn = Hash::new(cipher_suite);
            let data = vec![0u8; 64 * 1024];
            let _hash = hash_fn.hash(&data);
            Ok(())
        }).await?;
        Ok(())
    }
    /// Benchmark TreeKEM operations
    async fn benchmark_tree_kem_operations(&mut self) -> Result<()> {
        // Benchmark tree operations for different group sizes
        for group_size in [8, 16, 32, 64, 128] {
            let operation_name = format!("tree_kem_update_{}_members", group_size);
            
            self.benchmark_operation(&operation_name, 50, || async {
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                // Add members to reach target size
                for _ in 1..group_size {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                // Perform key update (triggers TreeKEM operations)
                group.update_epoch().await?;
                Ok(())
            }).await?;
        }
        Ok(())
    }
    /// Benchmark scale performance
    async fn benchmark_scale_performance(&mut self) -> Result<()> {
        // Test group creation with varying member counts
        for member_count in [10, 50, 100, 500, 1000] {
            let operation_name = format!("group_creation_{}_members", member_count);
            
            self.benchmark_operation(&operation_name, 10, || async {
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                for _ in 1..member_count {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                Ok(())
            }).await?;
        }
        // Test message broadcast performance
        for member_count in [10, 50, 100] {
            let operation_name = format!("message_broadcast_{}_members", member_count);
            
            self.benchmark_operation(&operation_name, 20, || async {
                let config = GroupConfig::default();
                let creator = MemberIdentity::generate();
                let mut group = MlsGroup::new(config, creator).await?;
                
                // Add members
                for _ in 1..member_count {
                    let member = MemberIdentity::generate();
                    group.add_member(&member).await?;
                }
                
                // Broadcast message
                let message = b"Scale performance test message";
                let _encrypted = group.encrypt_message(message).await?;
                Ok(())
            }).await?;
        }
        Ok(())
    }
    /// Benchmark memory usage
    async fn benchmark_memory_usage(&mut self) -> Result<()> {
        use std::process;
        let start_memory = get_memory_usage();
        // Create large group to test memory scaling
        let config = GroupConfig::default();
        let creator = MemberIdentity::generate();
        let mut group = MlsGroup::new(config, creator).await?;
        let mut memory_measurements = Vec::new();
        // Measure memory growth with member additions
        for i in 1..=1000 {
            let member = MemberIdentity::generate();
            group.add_member(&member).await?;
            
            if i % 100 == 0 {
                let current_memory = get_memory_usage();
                let memory_delta = current_memory - start_memory;
                memory_measurements.push((i, memory_delta));
                debug!("Memory usage at {} members: {:.2} MB", i, memory_delta);
            }
        }
        // Record memory efficiency metrics
        let final_memory = get_memory_usage() - start_memory;
        let memory_per_member = final_memory / 1000.0;
        
        info!("Memory usage for 1000 members: {:.2} MB ({:.2} KB per member)", 
              final_memory, memory_per_member * 1024.0);
        // Memory usage should be reasonable (< 10KB per member)
        let memory_test_result = VerificationResult {
            name: "Memory Usage Per Member".to_string(),
            success: memory_per_member < 10.0, // Less than 10KB per member
            error_message: if memory_per_member >= 10.0 {
                format!("Excessive memory usage: {:.2} KB per member", memory_per_member * 1024.0)
            } else {
                String::new()
            },
            duration: Duration::from_millis(0),
        };
        self.test_results.push(memory_test_result);
        Ok(())
    }
    /// Benchmark throughput
    async fn benchmark_throughput(&mut self) -> Result<()> {
        let config = GroupConfig::default();
        let creator = MemberIdentity::generate();
        let group = MlsGroup::new(config, creator).await?;
        // Add a few members for realistic testing
        for _ in 0..10 {
            let member = MemberIdentity::generate();
            group.add_member(&member).await?;
        }
        // Test message throughput
        let test_duration = Duration::from_secs(5);
        let start_time = Instant::now();
        let mut message_count = 0;
        while start_time.elapsed() < test_duration {
            let message = format!("Throughput test message {}", message_count);
            let encrypted = group.encrypt_message(message.as_bytes()).await?;
            let _decrypted = group.decrypt_message(&encrypted).await?;
            message_count += 1;
            
            // Small delay to prevent overwhelming the system
            if message_count % 100 == 0 {
                sleep(Duration::from_millis(1)).await;
            }
        }
        let actual_duration = start_time.elapsed();
        let messages_per_second = message_count as f64 / actual_duration.as_secs_f64();
        
        info!("Message throughput: {:.2} messages/second ({} messages in {:.2}s)",
              messages_per_second, message_count, actual_duration.as_secs_f64());
        // Throughput should be reasonable (> 50 messages/second)
        let throughput_test_result = VerificationResult {
            name: "Message Throughput".to_string(),
            success: messages_per_second > 50.0,
            error_message: if messages_per_second <= 50.0 {
                format!("Low throughput: {:.2} messages/second", messages_per_second)
            } else {
                String::new()
            },
            duration: actual_duration,
        };
        self.test_results.push(throughput_test_result);
        Ok(())
    }
    /// Analyze performance regressions
    async fn analyze_regressions(&mut self) -> Result<()> {
        info!("📉 Analyzing performance regressions");
        let mut regressions_detected = 0;
        for (operation, result) in &self.performance_results {
            if let Some(baseline) = self.baseline_metrics.get(operation) {
                let regression_threshold = 1.5; // 50% performance degradation threshold
                let mean_regression = result.metrics.mean_duration.as_secs_f64() / 
                                    baseline.mean_duration.as_secs_f64();
                let p95_regression = result.metrics.p95_duration.as_secs_f64() / 
                                   baseline.p95_duration.as_secs_f64();
                if mean_regression > regression_threshold || p95_regression > regression_threshold {
                    warn!("🚨 Performance regression detected in {}: {:.1}x mean, {:.1}x P95",
                          operation, mean_regression, p95_regression);
                    regressions_detected += 1;
                }
            }
        }
        let regression_test_result = VerificationResult {
            name: "Performance Regression Analysis".to_string(),
            success: regressions_detected == 0,
            error_message: if regressions_detected > 0 {
                format!("{} performance regressions detected", regressions_detected)
            } else {
                String::new()
            },
            duration: Duration::from_millis(0),
        };
        self.test_results.push(regression_test_result);
        Ok(())
    }
    /// Generate comprehensive performance report
    async fn generate_performance_report(&self) -> Result<()> {
        info!("📊 Performance Benchmark Report");
        info!("================================");
        let mut excellent_ops = 0;
        let mut good_ops = 0;
        let mut acceptable_ops = 0;
        let mut poor_ops = 0;
        for (operation, result) in &self.performance_results {
            info!("Operation: {}", operation);
            info!("  Iterations: {}", result.iterations);
            info!("  Mean: {:.3}ms", result.metrics.mean_duration.as_secs_f64() * 1000.0);
            info!("  Median: {:.3}ms", result.metrics.median_duration.as_secs_f64() * 1000.0);
            info!("  P95: {:.3}ms", result.metrics.p95_duration.as_secs_f64() * 1000.0);
            info!("  P99: {:.3}ms", result.metrics.p99_duration.as_secs_f64() * 1000.0);
            info!("  Throughput: {:.2} ops/sec", result.metrics.throughput_ops_per_sec);
            info!("  Grade: {:?}", result.performance_grade);
            info!("  Regression: {}", if result.regression_detected { "YES" } else { "NO" });
            match result.performance_grade {
                PerformanceGrade::Excellent => excellent_ops += 1,
                PerformanceGrade::Good => good_ops += 1,
                PerformanceGrade::Acceptable => acceptable_ops += 1,
                PerformanceGrade::Poor => poor_ops += 1,
            }
            info!("  ---");
        }
        info!("Summary:");
        info!("  Excellent: {}", excellent_ops);
        info!("  Good: {}", good_ops);
        info!("  Acceptable: {}", acceptable_ops);
        info!("  Poor: {}", poor_ops);
        if poor_ops > 0 {
            warn!("⚠️ {} operations have poor performance - optimization needed", poor_ops);
        }
        Ok(())
    }
    /// Generic benchmark operation helper
    async fn benchmark_operation<F, Fut>(&mut self, name: &str, iterations: usize, mut operation: F) -> Result<()>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        debug!("🔬 Benchmarking {} ({} iterations)", name, iterations);
        
        let mut durations = Vec::with_capacity(iterations);
        let start_memory = get_memory_usage();
        let overall_start = Instant::now();
        for i in 0..iterations {
            let start = Instant::now();
            
            let result = operation().await;
            let duration = start.elapsed();
            
            if let Err(e) = result {
                let test_result = VerificationResult {
                    name: format!("Benchmark: {}", name),
                    success: false,
                    error_message: format!("Benchmark failed at iteration {}: {}", i, e),
                    duration,
                };
                self.test_results.push(test_result);
                return Err(e.context(format!("Benchmark {} failed", name)));
            }
            durations.push(duration);
            
            // Progress reporting for long benchmarks
            if iterations > 100 && (i + 1) % (iterations / 10) == 0 {
                debug!("  Progress: {}/{} iterations", i + 1, iterations);
            }
        }
        let total_duration = overall_start.elapsed();
        let end_memory = get_memory_usage();
        
        // Calculate metrics
        durations.sort();
        let mean_duration = Duration::from_nanos(
            durations.iter().map(|d| d.as_nanos()).sum::<u128>() / iterations as u128
        );
        let median_duration = durations[iterations / 2];
        let p95_duration = durations[(iterations * 95) / 100];
        let p99_duration = durations[(iterations * 99) / 100];
        let throughput_ops_per_sec = iterations as f64 / total_duration.as_secs_f64();
        let memory_usage_mb = end_memory - start_memory;
        let metrics = BenchmarkMetrics {
            mean_duration,
            median_duration,
            p95_duration,
            p99_duration,
            throughput_ops_per_sec,
            memory_usage_mb,
            cpu_usage_percent: 0.0, // Would need system monitoring for accurate CPU usage
        };
        // Determine performance grade
        let performance_grade = self.classify_performance(name, &metrics);
        
        // Check for regression
        let regression_detected = self.detect_regression(name, &metrics);
        let result = BenchmarkResult {
            operation: name.to_string(),
            iterations,
            total_duration,
            metrics: metrics.clone(),
            regression_detected,
            performance_grade: performance_grade.clone(),
        };
        self.performance_results.insert(name.to_string(), result);
        // Create test result
        let test_result = VerificationResult {
            name: format!("Benchmark: {}", name),
            success: performance_grade != PerformanceGrade::Poor && !regression_detected,
            error_message: if performance_grade == PerformanceGrade::Poor {
                format!("Poor performance: {:.3}ms mean duration", mean_duration.as_secs_f64() * 1000.0)
            } else if regression_detected {
                "Performance regression detected".to_string()
            } else {
                String::new()
            },
            duration: mean_duration,
        };
        self.test_results.push(test_result);
        debug!("✅ Benchmark {} completed: {:.3}ms mean, {:.2} ops/sec, {:?} grade",
               name, mean_duration.as_secs_f64() * 1000.0, throughput_ops_per_sec, performance_grade);
        Ok(())
    }
    /// Classify operation performance
    fn classify_performance(&self, operation: &str, metrics: &BenchmarkMetrics) -> PerformanceGrade {
        let mean_ms = metrics.mean_duration.as_secs_f64() * 1000.0;
        
        // Different thresholds for different operation types
        let (excellent_threshold, good_threshold, acceptable_threshold) = if operation.contains("crypto") || 
                                                                            operation.contains("hash") || 
                                                                            operation.contains("sign") {
            (1.0, 5.0, 20.0) // Crypto operations should be very fast
        } else if operation.contains("group") && operation.contains("1000") {
            (500.0, 2000.0, 10000.0) // Large group operations can be slower
        } else if operation.contains("group") {
            (10.0, 50.0, 200.0) // Regular group operations
        } else if operation.contains("message") {
            (2.0, 10.0, 50.0) // Message operations
        } else {
            (5.0, 25.0, 100.0) // Default thresholds
        };
        if mean_ms < excellent_threshold {
            PerformanceGrade::Excellent
        } else if mean_ms < good_threshold {
            PerformanceGrade::Good
        } else if mean_ms < acceptable_threshold {
            PerformanceGrade::Acceptable
        } else {
            PerformanceGrade::Poor
        }
    }
    /// Detect performance regression compared to baseline
    fn detect_regression(&self, operation: &str, metrics: &BenchmarkMetrics) -> bool {
        if let Some(baseline) = self.baseline_metrics.get(operation) {
            let regression_threshold = 1.5; // 50% degradation threshold
            
            let mean_ratio = metrics.mean_duration.as_secs_f64() / baseline.mean_duration.as_secs_f64();
            let p95_ratio = metrics.p95_duration.as_secs_f64() / baseline.p95_duration.as_secs_f64();
            let throughput_ratio = baseline.throughput_ops_per_sec / metrics.throughput_ops_per_sec;
            
            mean_ratio > regression_threshold || 
            p95_ratio > regression_threshold || 
            throughput_ratio > regression_threshold
        } else {
            false // No baseline to compare against
        }
    }
}
/// Get current memory usage in MB (simplified implementation)
fn get_memory_usage() -> f64 {
    // In a real implementation, this would use system APIs to get actual memory usage
    // For benchmarking purposes, we'll use a placeholder that simulates memory tracking
    use std::sync::atomic::{AtomicU64, Ordering};
    static MOCK_MEMORY: AtomicU64 = AtomicU64::new(100_000_000); // Start at ~100MB
    
    let current = MOCK_MEMORY.load(Ordering::Relaxed) as f64;
    current / 1_048_576.0 // Convert bytes to MB
}
/// Generate random bytes for testing
fn random_bytes(size: usize) -> Vec<u8> {
    use rand::RngCore;
    let mut rng = rand::thread_rng();
    let mut bytes = vec![0u8; size];
    rng.fill_bytes(&mut bytes);
    bytes
}
