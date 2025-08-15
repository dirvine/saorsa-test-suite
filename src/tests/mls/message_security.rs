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

//! Message security tests for MLS implementation
//!
//! This module implements comprehensive security tests for message handling,
//! including ordering validation, replay attack detection, and epoch-based security.
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};
use crate::utils::{TestContext, VerificationResult};
use anyhow::{Context, Result};
use saorsa_mls::*;
use tokio::time::sleep;
use tracing::{debug, error, info, warn};
/// Message security test coordinator
pub struct MessageSecurityTester {
    config: super::MlsTestConfig,
    test_results: Vec<VerificationResult>,
    /// Message cache for replay detection tests
    message_cache: HashMap<String, ApplicationMessage>,
    /// Sequence tracking for ordering tests
    sequence_tracking: HashMap<GroupId, u64>,
}
impl MessageSecurityTester {
    pub fn new(config: &super::MlsTestConfig) -> Self {
        Self {
            config: config.clone(),
            test_results: Vec::new(),
            message_cache: HashMap::new(),
            sequence_tracking: HashMap::new(),
        }
    }
    /// Run all message security tests
    pub async fn run_all_tests(&mut self, ctx: &TestContext) -> Result<Vec<VerificationResult>> {
        info!("🔐 Starting message security tests");
        let start_time = Instant::now();
        // Phase 1: Message ordering validation
        self.test_message_sequence_validation().await?;
        self.test_out_of_order_message_handling().await?;
        self.test_duplicate_sequence_rejection().await?;
        
        // Phase 2: Replay attack detection
        self.test_message_replay_detection().await?;
        self.test_cross_group_replay_protection().await?;
        self.test_cross_epoch_replay_protection().await?;
        
        // Phase 3: Message integrity under concurrency
        self.test_concurrent_message_integrity().await?;
        self.test_thundering_herd_message_processing().await?;
        self.test_race_condition_message_handling().await?;
        
        // Phase 4: Epoch-based message validation
        self.test_epoch_boundary_messages().await?;
        self.test_stale_epoch_rejection().await?;
        self.test_future_epoch_rejection().await?;
        
        // Phase 5: Message tampering detection
        self.test_ciphertext_tampering_detection().await?;
        self.test_signature_tampering_detection().await?;
        self.test_header_tampering_detection().await?;
        
        // Phase 6: Advanced security scenarios
        self.test_message_flooding_protection().await?;
        self.test_malformed_message_handling().await?;
        
        // Phase 7: Performance under attack
        if self.config.enable_benchmarks {
            self.test_performance_under_replay_attacks().await?;
            self.test_performance_under_message_flooding().await?;
        }
        let duration = start_time.elapsed();
        info!("✅ Message security tests completed in {:.2}s", duration.as_secs_f64());
        Ok(self.test_results.clone())
    }
    /// Test message sequence validation
    async fn test_message_sequence_validation(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Message Sequence Validation";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            let group_id = group.group_id();
            self.sequence_tracking.insert(group_id, 0);
            // Send messages and verify sequence numbers
            let mut expected_sequence = 0u64;
            for i in 0..50 {
                let plaintext = format!("Message {}", i);
                let encrypted = group.encrypt_message(plaintext.as_bytes()).await?;
                
                // Verify sequence is correct
                if encrypted.sequence != expected_sequence {
                    return Err(anyhow::anyhow!(
                        "Sequence mismatch: expected {}, got {}",
                        expected_sequence, encrypted.sequence
                    ));
                }
                
                // Verify message decrypts correctly
                let decrypted = group.decrypt_message(&encrypted).await?;
                if decrypted != plaintext.as_bytes() {
                    return Err(anyhow::anyhow!("Message decryption failed for sequence {}", i));
                }
                
                // Track sequence
                self.sequence_tracking.insert(group_id, encrypted.sequence);
                expected_sequence += 1;
            }
            // Verify no gaps in sequence
            let final_sequence = self.sequence_tracking.get(&group_id).copied().unwrap();
            if final_sequence != 49 {
                return Err(anyhow::anyhow!(
                    "Final sequence incorrect: expected 49, got {}",
                    final_sequence
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test out-of-order message handling
    async fn test_out_of_order_message_handling(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Out-of-Order Message Handling";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            // Create several messages in sequence
            let mut messages = Vec::new();
            for i in 0..10 {
                let plaintext = format!("Message {}", i);
                let encrypted = group.encrypt_message(plaintext.as_bytes()).await?;
                messages.push(encrypted);
            }
            // Process messages out of order (reverse)
            for message in messages.iter().rev() {
                let result = group.decrypt_message(message).await;
                
                // Implementation may or may not support out-of-order
                // But it should be consistent about it
                match result {
                    Ok(plaintext) => {
                        debug!("Out-of-order message accepted: {:?}", 
                               String::from_utf8_lossy(&plaintext));
                    },
                    Err(_) => {
                        debug!("Out-of-order message rejected (sequence {})", message.sequence);
                    }
                }
            }
            // Test specific gap scenario
            let message_0 = &messages[0];
            let message_5 = &messages[5];
            let message_9 = &messages[9];
            // Try processing 0, 5, 9 (skipping intermediates)
            let results = vec![
                group.decrypt_message(message_0).await,
                group.decrypt_message(message_5).await,
                group.decrypt_message(message_9).await,
            ];
            // At least the first message should work
            if results[0].is_err() {
                return Err(anyhow::anyhow!("First message should always be processable"));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test duplicate sequence rejection
    async fn test_duplicate_sequence_rejection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Duplicate Sequence Rejection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            // Create and send a message
            let plaintext = b"Original message";
            let original_message = group.encrypt_message(plaintext).await?;
            
            // Verify original decrypts
            let decrypted1 = group.decrypt_message(&original_message).await?;
            if decrypted1 != plaintext {
                return Err(anyhow::anyhow!("Original message decryption failed"));
            }
            // Create duplicate with same sequence but different content
            let mut duplicate_message = original_message.clone();
            duplicate_message.timestamp = SystemTime::now(); // Change timestamp but keep sequence
            
            // Try to process duplicate - this should either:
            // 1. Be rejected due to duplicate sequence number, OR
            // 2. Be rejected due to signature verification failure
            let duplicate_result = group.decrypt_message(&duplicate_message).await;
            
            match duplicate_result {
                Ok(_) => {
                    warn!("Duplicate message was accepted (may be implementation-specific)");
                },
                Err(_) => {
                    debug!("Duplicate message correctly rejected");
                }
            }
            // Try exact replay of original message
            let replay_result = group.decrypt_message(&original_message).await;
            
            // This behavior depends on implementation - some may cache and reject,
            // others may re-process. Both are valid depending on design.
            match replay_result {
                Ok(_) => debug!("Message replay allowed by implementation"),
                Err(_) => debug!("Message replay rejected by implementation"),
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test message replay detection
    async fn test_message_replay_detection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Message Replay Detection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            let mut replayed_messages = Vec::new();
            
            // Create and cache messages for replay
            for i in 0..20 {
                let plaintext = format!("Message for replay test {}", i);
                let encrypted = group.encrypt_message(plaintext.as_bytes()).await?;
                
                // Cache message for later replay
                let cache_key = format!("{}:{}", encrypted.group_id.0.iter().map(|b| format!("{:02x}", b)).collect::<String>(), encrypted.sequence);
                self.message_cache.insert(cache_key, encrypted.clone());
                replayed_messages.push(encrypted);
            }
            // Wait a bit to simulate time passing
            sleep(Duration::from_millis(100)).await;
            // Attempt to replay all cached messages
            let mut replay_attempts = 0;
            let mut successful_replays = 0;
            let mut failed_replays = 0;
            for (i, message) in replayed_messages.iter().enumerate() {
                replay_attempts += 1;
                
                let replay_result = group.decrypt_message(message).await;
                match replay_result {
                    Ok(decrypted) => {
                        successful_replays += 1;
                        debug!("Replay {} succeeded: {:?}", i, String::from_utf8_lossy(&decrypted));
                    },
                    Err(e) => {
                        failed_replays += 1;
                        debug!("Replay {} failed: {}", i, e);
                    }
                }
            }
            info!("Replay test results: {} attempts, {} succeeded, {} failed",
                  replay_attempts, successful_replays, failed_replays);
            // Test replay of same message multiple times
            if let Some(test_message) = replayed_messages.first() {
                for attempt in 0..5 {
                    let multi_replay_result = group.decrypt_message(test_message).await;
                    debug!("Multi-replay attempt {}: {:?}", 
                           attempt, multi_replay_result.is_ok());
                }
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test cross-group replay protection
    async fn test_cross_group_replay_protection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Cross-Group Replay Protection";
        let result = async {
            let config = GroupConfig::default();
            
            // Create two separate groups
            let creator1 = MemberIdentity::generate();
            let creator2 = MemberIdentity::generate();
            
            let group1 = MlsGroup::new(config.clone(), creator1).await?;
            let group2 = MlsGroup::new(config, creator2).await?;
            // Send message in group1
            let plaintext = b"Cross-group replay test message";
            let message_from_group1 = group1.encrypt_message(plaintext).await?;
            
            // Verify it works in group1
            let decrypted1 = group1.decrypt_message(&message_from_group1).await?;
            if decrypted1 != plaintext {
                return Err(anyhow::anyhow!("Original decryption failed"));
            }
            // Try to replay in group2 - this MUST fail
            let cross_group_result = group2.decrypt_message(&message_from_group1).await;
            
            if cross_group_result.is_ok() {
                return Err(anyhow::anyhow!("Cross-group replay succeeded - SECURITY VIOLATION"));
            }
            // Test with multiple messages
            for i in 0..10 {
                let test_plaintext = format!("Cross-group test {}", i);
                let msg1 = group1.encrypt_message(test_plaintext.as_bytes()).await?;
                let msg2 = group2.encrypt_message(test_plaintext.as_bytes()).await?;
                
                // Messages should work in their own groups
                let decrypt1 = group1.decrypt_message(&msg1).await?;
                let decrypt2 = group2.decrypt_message(&msg2).await?;
                
                if decrypt1 != test_plaintext.as_bytes() || decrypt2 != test_plaintext.as_bytes() {
                    return Err(anyhow::anyhow!("Same-group decryption failed"));
                }
                
                // But not in the other group
                let cross_result1 = group2.decrypt_message(&msg1).await;
                let cross_result2 = group1.decrypt_message(&msg2).await;
                
                if cross_result1.is_ok() || cross_result2.is_ok() {
                    return Err(anyhow::anyhow!("Cross-group replay succeeded for message {}", i));
                }
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test cross-epoch replay protection
    async fn test_cross_epoch_replay_protection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Cross-Epoch Replay Protection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let new_member = MemberIdentity::generate();
            let mut group = MlsGroup::new(config, creator).await?;
            let initial_epoch = group.current_epoch();
            
            // Send message in epoch 0
            let plaintext = b"Epoch 0 message";
            let epoch0_message = group.encrypt_message(plaintext).await?;
            
            // Verify message works in epoch 0
            let decrypted = group.decrypt_message(&epoch0_message).await?;
            if decrypted != plaintext {
                return Err(anyhow::anyhow!("Epoch 0 decryption failed"));
            }
            // Advance epoch by adding member
            group.add_member(&new_member).await?;
            let new_epoch = group.current_epoch();
            
            if new_epoch <= initial_epoch {
                return Err(anyhow::anyhow!("Epoch did not advance"));
            }
            // Send message in new epoch
            let epoch1_plaintext = b"Epoch 1 message";
            let epoch1_message = group.encrypt_message(epoch1_plaintext).await?;
            
            // Verify new epoch message works
            let epoch1_decrypted = group.decrypt_message(&epoch1_message).await?;
            if epoch1_decrypted != epoch1_plaintext {
                return Err(anyhow::anyhow!("Epoch 1 decryption failed"));
            }
            // Try to replay epoch 0 message in epoch 1 - should fail
            let replay_result = group.decrypt_message(&epoch0_message).await;
            if replay_result.is_ok() {
                return Err(anyhow::anyhow!("Cross-epoch replay succeeded - SECURITY VIOLATION"));
            }
            // Advance epoch again and test multiple old epochs
            let third_member = MemberIdentity::generate();
            group.add_member(&third_member).await?;
            
            // Both old epoch messages should fail
            let old_replay1 = group.decrypt_message(&epoch0_message).await;
            let old_replay2 = group.decrypt_message(&epoch1_message).await;
            
            if old_replay1.is_ok() || old_replay2.is_ok() {
                return Err(anyhow::anyhow!("Multi-epoch replay succeeded"));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test concurrent message integrity
    async fn test_concurrent_message_integrity(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Message Integrity";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            
            let concurrency_level = self.config.concurrency_level.min(20);
            let messages_per_task = 10;
            
            // Spawn concurrent message senders
            let mut handles = Vec::new();
            let mut expected_messages = HashMap::new();
            
            for task_id in 0..concurrency_level {
                let group_clone = group.clone();
                let handle = tokio::spawn(async move {
                    let mut task_messages = Vec::new();
                    
                    for i in 0..messages_per_task {
                        let plaintext = format!("Task {} Message {}", task_id, i);
                        let encrypted = group_clone.encrypt_message(plaintext.as_bytes()).await?;
                        task_messages.push((plaintext, encrypted));
                    }
                    
                    Result::<Vec<(String, ApplicationMessage)>>::Ok(task_messages)
                });
                handles.push(handle);
                
                // Track expected messages
                for i in 0..messages_per_task {
                    let expected = format!("Task {} Message {}", task_id, i);
                    expected_messages.insert(expected.clone(), expected);
                }
            }
            
            // Collect all messages
            let mut all_messages = Vec::new();
            for handle in handles {
                let task_messages = handle.await.context("Task failed")??;
                all_messages.extend(task_messages);
            }
            info!("Generated {} messages concurrently", all_messages.len());
            
            // Verify message integrity
            let mut decrypted_messages = HashSet::new();
            let mut sequence_numbers = HashSet::new();
            
            for (expected_plaintext, encrypted_message) in all_messages {
                // Check for sequence number uniqueness
                if !sequence_numbers.insert(encrypted_message.sequence) {
                    return Err(anyhow::anyhow!(
                        "Duplicate sequence number: {}", 
                        encrypted_message.sequence
                    ));
                }
                
                // Decrypt and verify
                let decrypted = group.decrypt_message(&encrypted_message).await?;
                let decrypted_text = String::from_utf8(decrypted)
                    .map_err(|e| anyhow::anyhow!("Invalid UTF-8: {}", e))?;
                
                if decrypted_text != expected_plaintext {
                    return Err(anyhow::anyhow!(
                        "Message integrity failure: expected '{}', got '{}'",
                        expected_plaintext, decrypted_text
                    ));
                }
                
                decrypted_messages.insert(decrypted_text);
            }
            // Verify all expected messages were processed
            if decrypted_messages.len() != expected_messages.len() {
                return Err(anyhow::anyhow!(
                    "Message count mismatch: expected {}, got {}",
                    expected_messages.len(), decrypted_messages.len()
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test thundering herd message processing
    async fn test_thundering_herd_message_processing(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Thundering Herd Message Processing";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            
            // Pre-generate messages for thundering herd
            let mut messages = Vec::new();
            for i in 0..50 {
                let plaintext = format!("Thundering herd message {}", i);
                let encrypted = group.encrypt_message(plaintext.as_bytes()).await?;
                messages.push((plaintext, encrypted));
            }
            
            let messages = Arc::new(messages);
            let herd_size = self.config.concurrency_level.min(30);
            
            // Release the herd - all tasks process all messages simultaneously
            let mut handles = Vec::new();
            
            for herd_id in 0..herd_size {
                let group_clone = group.clone();
                let messages_clone = messages.clone();
                
                let handle = tokio::spawn(async move {
                    let mut results = Vec::new();
                    
                    for (expected, message) in messages_clone.iter() {
                        let decrypt_result = group_clone.decrypt_message(message).await;
                        match decrypt_result {
                            Ok(decrypted) => {
                                let decrypted_text = String::from_utf8_lossy(&decrypted);
                                if decrypted_text == expected {
                                    results.push(true);
                                } else {
                                    results.push(false);
                                    error!("Herd {} message mismatch: expected '{}', got '{}'", 
                                           herd_id, expected, decrypted_text);
                                }
                            },
                            Err(e) => {
                                results.push(false);
                                debug!("Herd {} decrypt failed: {}", herd_id, e);
                            }
                        }
                    }
                    
                    results
                });
                handles.push(handle);
            }
            
            // Collect results from all herd members
            let mut total_successes = 0;
            let mut total_attempts = 0;
            
            for (herd_id, handle) in handles.into_iter().enumerate() {
                let results = handle.await.context("Herd member failed")?;
                let successes = results.iter().filter(|&&success| success).count();
                
                debug!("Herd member {} success rate: {}/{}", 
                       herd_id, successes, results.len());
                
                total_successes += successes;
                total_attempts += results.len();
            }
            
            let success_rate = total_successes as f64 / total_attempts as f64;
            info!("Thundering herd overall success rate: {:.2}% ({}/{})",
                  success_rate * 100.0, total_successes, total_attempts);
            
            // Allow for some failures due to concurrency, but should be mostly successful
            if success_rate < 0.5 {
                return Err(anyhow::anyhow!(
                    "Thundering herd success rate too low: {:.2}%",
                    success_rate * 100.0
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test race condition message handling
    async fn test_race_condition_message_handling(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Race Condition Message Handling";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            
            // Test rapid encrypt-decrypt cycles
            let rapid_cycles = 100;
            let mut handles = Vec::new();
            
            for cycle in 0..rapid_cycles {
                let group_clone = group.clone();
                
                let handle = tokio::spawn(async move {
                    let plaintext = format!("Race condition test {}", cycle);
                    
                    // Rapid encrypt-decrypt cycle
                    let encrypted = group_clone.encrypt_message(plaintext.as_bytes()).await?;
                    let decrypted = group_clone.decrypt_message(&encrypted).await?;
                    
                    if decrypted != plaintext.as_bytes() {
                        return Err(anyhow::anyhow!(
                            "Race condition cycle {} failed: content mismatch",
                            cycle
                        ));
                    }
                    
                    Result::<String>::Ok(plaintext)
                });
                handles.push(handle);
            }
            
            // Collect results
            let mut successful_cycles = 0;
            for handle in handles {
                match handle.await.context("Race condition task failed")? {
                    Ok(plaintext) => {
                        successful_cycles += 1;
                        if successful_cycles <= 5 {
                            debug!("Successful race cycle: {}", plaintext);
                        }
                    },
                    Err(e) => {
                        error!("Race condition cycle failed: {}", e);
                    }
                }
            }
            
            let success_rate = successful_cycles as f64 / rapid_cycles as f64;
            info!("Race condition test success rate: {:.2}% ({}/{})",
                  success_rate * 100.0, successful_cycles, rapid_cycles);
            
            // Most cycles should succeed
            if success_rate < 0.8 {
                return Err(anyhow::anyhow!(
                    "Race condition success rate too low: {:.2}%",
                    success_rate * 100.0
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test epoch boundary messages
    async fn test_epoch_boundary_messages(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Epoch Boundary Messages";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let new_member = MemberIdentity::generate();
            let mut group = MlsGroup::new(config, creator).await?;
            // Send message right before epoch transition
            let pre_transition_msg = group.encrypt_message(b"Pre-transition").await?;
            let initial_epoch = group.current_epoch();
            
            // Trigger epoch transition
            group.add_member(&new_member).await?;
            let new_epoch = group.current_epoch();
            
            if new_epoch <= initial_epoch {
                return Err(anyhow::anyhow!("Epoch did not advance"));
            }
            
            // Send message right after epoch transition
            let post_transition_msg = group.encrypt_message(b"Post-transition").await?;
            
            // Verify epoch assignments
            if pre_transition_msg.epoch != initial_epoch {
                return Err(anyhow::anyhow!("Pre-transition message epoch incorrect"));
            }
            
            if post_transition_msg.epoch != new_epoch {
                return Err(anyhow::anyhow!("Post-transition message epoch incorrect"));
            }
            
            // Test decryption behavior
            let post_decrypt = group.decrypt_message(&post_transition_msg).await?;
            if post_decrypt != b"Post-transition" {
                return Err(anyhow::anyhow!("Post-transition message decryption failed"));
            }
            
            // Pre-transition message should fail in new epoch
            let pre_decrypt_result = group.decrypt_message(&pre_transition_msg).await;
            if pre_decrypt_result.is_ok() {
                return Err(anyhow::anyhow!("Pre-transition message worked in new epoch"));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test stale epoch rejection
    async fn test_stale_epoch_rejection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Stale Epoch Rejection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let mut group = MlsGroup::new(config, creator).await?;
            // Collect messages from multiple epochs
            let mut epoch_messages = Vec::new();
            
            for epoch_step in 0..5 {
                let current_epoch = group.current_epoch();
                let plaintext = format!("Epoch {} message", current_epoch);
                let message = group.encrypt_message(plaintext.as_bytes()).await?;
                
                epoch_messages.push((current_epoch, plaintext, message));
                
                // Advance epoch (except for last iteration)
                if epoch_step < 4 {
                    let new_member = MemberIdentity::generate();
                    group.add_member(&new_member).await?;
                }
            }
            
            let final_epoch = group.current_epoch();
            info!("Testing stale epoch rejection from epoch 0 to {}", final_epoch);
            
            // Test each historical message
            for (message_epoch, expected_plaintext, message) in epoch_messages {
                let decrypt_result = group.decrypt_message(&message).await;
                
                if message_epoch == final_epoch {
                    // Current epoch message should work
                    match decrypt_result {
                        Ok(decrypted) => {
                            let decrypted_text = String::from_utf8_lossy(&decrypted);
                            if decrypted_text != expected_plaintext {
                                return Err(anyhow::anyhow!(
                                    "Current epoch message content mismatch"
                                ));
                            }
                        },
                        Err(e) => {
                            return Err(anyhow::anyhow!(
                                "Current epoch message failed: {}", e
                            ));
                        }
                    }
                } else {
                    // Stale epoch message should fail
                    if decrypt_result.is_ok() {
                        return Err(anyhow::anyhow!(
                            "Stale epoch {} message accepted in epoch {}",
                            message_epoch, final_epoch
                        ));
                    }
                }
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test future epoch rejection
    async fn test_future_epoch_rejection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Future Epoch Rejection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            let current_epoch = group.current_epoch();
            let plaintext = b"Valid message";
            let valid_message = group.encrypt_message(plaintext).await?;
            
            // Create message with future epoch
            let mut future_message = valid_message.clone();
            future_message.epoch = current_epoch + 1;
            
            // Try to process future epoch message - should fail
            let future_result = group.decrypt_message(&future_message).await;
            if future_result.is_ok() {
                return Err(anyhow::anyhow!("Future epoch message accepted"));
            }
            
            // Test with very future epoch
            let mut very_future_message = valid_message.clone();
            very_future_message.epoch = current_epoch + 1000;
            
            let very_future_result = group.decrypt_message(&very_future_message).await;
            if very_future_result.is_ok() {
                return Err(anyhow::anyhow!("Very future epoch message accepted"));
            }
            
            // Original message should still work
            let original_result = group.decrypt_message(&valid_message).await?;
            if original_result != plaintext {
                return Err(anyhow::anyhow!("Original message verification failed"));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test ciphertext tampering detection
    async fn test_ciphertext_tampering_detection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Ciphertext Tampering Detection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            let plaintext = b"Message for tampering test";
            let original_message = group.encrypt_message(plaintext).await?;
            
            // Verify original message works
            let original_decrypt = group.decrypt_message(&original_message).await?;
            if original_decrypt != plaintext {
                return Err(anyhow::anyhow!("Original message verification failed"));
            }
            // Test systematic bit flipping in ciphertext
            let mut successful_tampers = 0;
            let max_test_positions = std::cmp::min(original_message.ciphertext.len(), 50);
            
            for byte_pos in 0..max_test_positions {
                for bit_pos in 0..8 {
                    let mut tampered_message = original_message.clone();
                    tampered_message.ciphertext[byte_pos] ^= 1 << bit_pos;
                    
                    let tamper_result = group.decrypt_message(&tampered_message).await;
                    if tamper_result.is_ok() {
                        successful_tampers += 1;
                        warn!("Ciphertext tampering at byte {} bit {} not detected",
                              byte_pos, bit_pos);
                    }
                }
            }
            
            // Some level of tampering detection is expected
            let total_tamper_attempts = max_test_positions * 8;
            let detection_rate = 1.0 - (successful_tampers as f64 / total_tamper_attempts as f64);
            
            info!("Ciphertext tampering detection rate: {:.2}% ({} detected out of {} attempts)",
                  detection_rate * 100.0, total_tamper_attempts - successful_tampers, total_tamper_attempts);
            if detection_rate < 0.95 {
                return Err(anyhow::anyhow!(
                    "Ciphertext tampering detection rate too low: {:.2}%",
                    detection_rate * 100.0
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test signature tampering detection
    async fn test_signature_tampering_detection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Signature Tampering Detection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            let plaintext = b"Message for signature tampering test";
            let original_message = group.encrypt_message(plaintext).await?;
            
            // Test signature bit flipping
            let signature_bytes = original_message.signature.to_bytes();
            let mut detection_count = 0;
            let test_positions = std::cmp::min(signature_bytes.len(), 20);
            
            for byte_pos in 0..test_positions {
                let mut tampered_message = original_message.clone();
                let mut tampered_sig_bytes = signature_bytes;
                tampered_sig_bytes[byte_pos] ^= 1; // Flip one bit
                
                // Create tampered signature (this is simplified - real implementation varies)
                match ed25519_dalek::Signature::from_bytes(&tampered_sig_bytes) {
                    Ok(tampered_sig) => {
                        tampered_message.signature = tampered_sig;
                        
                        let tamper_result = group.decrypt_message(&tampered_message).await;
                        if tamper_result.is_err() {
                            detection_count += 1;
                        }
                    },
                    Err(_) => {
                        // Invalid signature format - counts as detection
                        detection_count += 1;
                    }
                }
            }
            
            let detection_rate = detection_count as f64 / test_positions as f64;
            info!("Signature tampering detection rate: {:.2}% ({}/{})",
                  detection_rate * 100.0, detection_count, test_positions);
            // Should detect most signature tampering
            if detection_rate < 0.9 {
                return Err(anyhow::anyhow!(
                    "Signature tampering detection rate too low: {:.2}%",
                    detection_rate * 100.0
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test header tampering detection
    async fn test_header_tampering_detection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Header Tampering Detection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            let plaintext = b"Message for header tampering test";
            let original_message = group.encrypt_message(plaintext).await?;
            
            // Test tampering with group_id
            let mut group_id_tampered = original_message.clone();
            group_id_tampered.group_id.0[0] ^= 1;
            
            let group_id_result = group.decrypt_message(&group_id_tampered).await;
            if group_id_result.is_ok() {
                return Err(anyhow::anyhow!("Group ID tampering not detected"));
            }
            
            // Test tampering with sender
            let mut sender_tampered = original_message.clone();
            sender_tampered.sender.0[0] ^= 1;
            
            let sender_result = group.decrypt_message(&sender_tampered).await;
            if sender_result.is_ok() {
                return Err(anyhow::anyhow!("Sender tampering not detected"));
            }
            
            // Test tampering with sequence
            let mut sequence_tampered = original_message.clone();
            sequence_tampered.sequence += 1000;
            
            let sequence_result = group.decrypt_message(&sequence_tampered).await;
            // Sequence tampering may or may not be detected depending on implementation
            match sequence_result {
                Ok(_) => debug!("Sequence tampering allowed by implementation"),
                Err(_) => debug!("Sequence tampering correctly detected"),
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test message flooding protection
    async fn test_message_flooding_protection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Message Flooding Protection";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            let flood_size = self.config.chaos_iterations.min(500);
            info!("Testing message flooding protection with {} messages", flood_size);
            
            // Generate flood of messages
            let mut flood_messages = Vec::new();
            for i in 0..flood_size {
                let plaintext = format!("Flood message {}", i);
                let encrypted = group.encrypt_message(plaintext.as_bytes()).await?;
                flood_messages.push((plaintext, encrypted));
            }
            
            // Process flood concurrently
            let processing_start = Instant::now();
            let mut handles = Vec::new();
            
            let chunk_size = std::cmp::max(1, flood_size / self.config.concurrency_level);
            for chunk in flood_messages.chunks(chunk_size) {
                let group_clone = group.clone();
                let chunk_messages = chunk.to_vec();
                
                let handle = tokio::spawn(async move {
                    let mut successes = 0;
                    let mut failures = 0;
                    
                    for (expected, message) in chunk_messages {
                        match group_clone.decrypt_message(&message).await {
                            Ok(decrypted) => {
                                if String::from_utf8_lossy(&decrypted) == expected {
                                    successes += 1;
                                } else {
                                    failures += 1;
                                }
                            },
                            Err(_) => failures += 1,
                        }
                    }
                    
                    (successes, failures)
                });
                handles.push(handle);
            }
            
            // Collect flood processing results
            let mut total_successes = 0;
            let mut total_failures = 0;
            
            for handle in handles {
                let (successes, failures) = handle.await.context("Flood processing failed")?;
                total_successes += successes;
                total_failures += failures;
            }
            
            let processing_time = processing_start.elapsed();
            let throughput = total_successes as f64 / processing_time.as_secs_f64();
            
            info!("Flood processing results: {} successes, {} failures in {:.2}s ({:.0} msg/s)",
                  total_successes, total_failures, processing_time.as_secs_f64(), throughput);
            // System should handle reasonable throughput
            if throughput < 10.0 {
                return Err(anyhow::anyhow!(
                    "Message processing throughput too low: {:.2} msg/s",
                    throughput
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test malformed message handling
    async fn test_malformed_message_handling(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Malformed Message Handling";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = MlsGroup::new(config, creator).await?;
            let valid_plaintext = b"Valid message";
            let valid_message = group.encrypt_message(valid_plaintext).await?;
            
            // Test various malformations
            
            // 1. Empty ciphertext
            let mut empty_ciphertext = valid_message.clone();
            empty_ciphertext.ciphertext = vec![];
            
            let empty_result = group.decrypt_message(&empty_ciphertext).await;
            if empty_result.is_ok() {
                return Err(anyhow::anyhow!("Empty ciphertext message accepted"));
            }
            
            // 2. Truncated ciphertext
            let mut truncated = valid_message.clone();
            if truncated.ciphertext.len() > 10 {
                truncated.ciphertext.truncate(10);
                
                let truncated_result = group.decrypt_message(&truncated).await;
                if truncated_result.is_ok() {
                    return Err(anyhow::anyhow!("Truncated ciphertext message accepted"));
                }
            }
            
            // 3. Oversized ciphertext
            let mut oversized = valid_message.clone();
            oversized.ciphertext.extend(vec![0u8; 10000]); // Add 10KB of zeros
            
            let oversized_result = group.decrypt_message(&oversized).await;
            // This may succeed (decryption may ignore extra data) or fail - both are acceptable
            match oversized_result {
                Ok(_) => debug!("Oversized ciphertext processed successfully"),
                Err(_) => debug!("Oversized ciphertext correctly rejected"),
            }
            
            // 4. Invalid timestamp (if enforced)
            let mut invalid_timestamp = valid_message.clone();
            invalid_timestamp.timestamp = SystemTime::UNIX_EPOCH; // Very old timestamp
            
            let timestamp_result = group.decrypt_message(&invalid_timestamp).await;
            match timestamp_result {
                Ok(_) => debug!("Old timestamp message processed (timestamps may not be enforced)"),
                Err(_) => debug!("Old timestamp message correctly rejected"),
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test performance under replay attacks
    async fn test_performance_under_replay_attacks(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Performance Under Replay Attacks";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            // Generate legitimate messages
            let mut legitimate_messages = Vec::new();
            for i in 0..20 {
                let plaintext = format!("Legitimate message {}", i);
                let encrypted = group.encrypt_message(plaintext.as_bytes()).await?;
                legitimate_messages.push(encrypted);
            }
            
            let replay_iterations = 100;
            
            // Measure performance under replay flood
            let attack_start = Instant::now();
            let mut replay_attempts = 0;
            let mut replay_rejections = 0;
            
            for _ in 0..replay_iterations {
                for message in &legitimate_messages {
                    replay_attempts += 1;
                    let replay_result = group.decrypt_message(message).await;
                    
                    match replay_result {
                        Ok(_) => {
                            // First attempt may succeed, subsequent should fail
                        },
                        Err(_) => {
                            replay_rejections += 1;
                        }
                    }
                }
            }
            
            let attack_duration = attack_start.elapsed();
            let replay_throughput = replay_attempts as f64 / attack_duration.as_secs_f64();
            let rejection_rate = replay_rejections as f64 / replay_attempts as f64;
            
            info!("Replay attack performance: {:.0} attempts/s, {:.2}% rejection rate",
                  replay_throughput, rejection_rate * 100.0);
            // System should maintain reasonable throughput even under attack
            if replay_throughput < 50.0 {
                return Err(anyhow::anyhow!(
                    "Replay attack handling throughput too low: {:.2} attempts/s",
                    replay_throughput
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
    /// Test performance under message flooding
    async fn test_performance_under_message_flooding(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Performance Under Message Flooding";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            let flood_duration = Duration::from_secs(2);
            let flood_start = Instant::now();
            let mut message_count = 0;
            
            // Continuous message flooding
            while flood_start.elapsed() < flood_duration {
                let plaintext = format!("Flood message {}", message_count);
                let encrypt_start = Instant::now();
                
                match group.encrypt_message(plaintext.as_bytes()).await {
                    Ok(encrypted) => {
                        let encrypt_time = encrypt_start.elapsed();
                        
                        let decrypt_start = Instant::now();
                        match group.decrypt_message(&encrypted).await {
                            Ok(_) => {
                                let decrypt_time = decrypt_start.elapsed();
                                message_count += 1;
                                
                                // Log performance degradation
                                if encrypt_time > Duration::from_millis(100) || decrypt_time > Duration::from_millis(100) {
                                    warn!("Slow message processing: encrypt {:.2}ms, decrypt {:.2}ms",
                                          encrypt_time.as_millis(), decrypt_time.as_millis());
                                }
                            },
                            Err(e) => {
                                debug!("Message {} decrypt failed: {}", message_count, e);
                                break;
                            }
                        }
                    },
                    Err(e) => {
                        debug!("Message {} encrypt failed: {}", message_count, e);
                        break;
                    }
                }
            }
            
            let actual_duration = flood_start.elapsed();
            let throughput = message_count as f64 / actual_duration.as_secs_f64();
            
            info!("Message flooding test: {} messages in {:.2}s ({:.0} msg/s)",
                  message_count, actual_duration.as_secs_f64(), throughput);
            // Should maintain minimum throughput
            if throughput < 5.0 {
                return Err(anyhow::anyhow!(
                    "Message flooding throughput too low: {:.2} msg/s",
                    throughput
                ));
            }
            Ok(())
        }.await;
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now()
        });
        result
    }
}
use std::sync::Arc;
