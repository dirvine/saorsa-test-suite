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

//! Concurrent operations tests for MLS implementation
//!
//! This module tests the MLS implementation under high concurrency scenarios,
//! including simultaneous member operations, message processing, and group state changes.
use std::collections::HashMap;
use std::time::SystemTime;
use crate::utils::{TestContext, VerificationResult};
use anyhow::{Context, Result};
use saorsa_mls::*;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock, Semaphore};
use tracing::{debug, error, info, warn};
/// Concurrent operations test coordinator
pub struct ConcurrentOperationsTester {
    config: super::MlsTestConfig,
    test_results: Vec<VerificationResult>,
}
impl ConcurrentOperationsTester {
    pub fn new(config: &super::MlsTestConfig) -> Self {
        Self {
            config: config.clone(),
            test_results: Vec::new(),
        }
    }
    /// Run all concurrent operations tests
    pub async fn run_all_tests(&mut self, ctx: &TestContext) -> Result<Vec<VerificationResult>> {
        info!("🔄 Starting concurrent operations tests");
        let start_time = Instant::now();
        // Phase 1: Concurrent member operations
        self.test_concurrent_member_additions().await?;
        self.test_concurrent_member_removals().await?;
        self.test_mixed_concurrent_operations().await?;
        // Phase 2: Concurrent message operations
        self.test_concurrent_message_encryption().await?;
        self.test_concurrent_message_decryption().await?;
        self.test_concurrent_encrypt_decrypt().await?;
        // Phase 3: Concurrent group operations
        self.test_concurrent_group_creation().await?;
        self.test_concurrent_epoch_transitions().await?;
        self.test_concurrent_state_queries().await?;
        // Phase 4: High-stress concurrent scenarios
        self.test_thundering_herd_member_operations().await?;
        self.test_concurrent_group_modifications().await?;
        self.test_race_condition_detection().await?;
        // Phase 5: Concurrent error handling
        self.test_concurrent_error_scenarios().await?;
        self.test_concurrent_resource_exhaustion().await?;
        let duration = start_time.elapsed();
        info!("✅ Concurrent operations tests completed in {:.2}s", duration.as_secs_f64());
        Ok(self.test_results.clone())
    }
    /// Test concurrent member additions
    async fn test_concurrent_member_additions(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Member Additions";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(Mutex::new(MlsGroup::new(config, creator).await?));
            let num_concurrent = self.config.concurrency_level.min(50);
            let mut handles = Vec::new();
            info!("Testing {} concurrent member additions", num_concurrent);
            // Generate members to add
            let members: Vec<_> = (0..num_concurrent)
                .map(|_| MemberIdentity::generate())
                .collect();
            // Spawn concurrent addition tasks
            for member in members {
                let group_clone = Arc::clone(&group);
                let handle = tokio::spawn(async move {
                    let mut group_guard = group_clone.lock().await;
                    group_guard.add_member(&member).await
                });
                handles.push((handle, member.id));
            }
            // Wait for all additions to complete
            let mut successful_additions = 0;
            let mut failed_additions = 0;
            let mut added_member_ids = Vec::new();
            for (handle, member_id) in handles {
                match handle.await.unwrap() {
                    Ok(_) => {
                        successful_additions += 1;
                        added_member_ids.push(member_id);
                    }
                    Err(e) => {
                        failed_additions += 1;
                        debug!("Member addition failed: {}", e);
                    }
                }
            }
            // Verify group state
            let final_group = group.lock().await;
            let final_member_count = final_group.member_count();
            
            info!("Successful additions: {}, Failed: {}, Final count: {}", 
                  successful_additions, failed_additions, final_member_count);
            // At least some additions should succeed
            if successful_additions == 0 {
                return Err(anyhow::anyhow!("No concurrent additions succeeded"));
            }
            // Final count should match successful additions + creator
            if final_member_count != successful_additions + 1 {
                return Err(anyhow::anyhow!(
                    "Final member count {} != successful additions {} + 1",
                    final_member_count, successful_additions
                ));
            }
            // Verify all successfully added members are active
            for member_id in &added_member_ids {
                if !final_group.is_member_active(member_id) {
                    return Err(anyhow::anyhow!("Successfully added member {:?} not active", member_id));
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
    /// Test concurrent member removals
    async fn test_concurrent_member_removals(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Member Removals";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let mut initial_group = MlsGroup::new(config, creator).await?;
            let num_members = self.config.concurrency_level.min(50);
            let mut member_ids = Vec::new();
            // Add members first
            for _ in 0..num_members {
                let member = MemberIdentity::generate();
                member_ids.push(member.id);
                initial_group.add_member(&member).await?;
            }
            let group = Arc::new(Mutex::new(initial_group));
            let mut handles = Vec::new();
            info!("Testing {} concurrent member removals", num_members);
            // Spawn concurrent removal tasks
            for member_id in member_ids.clone() {
                let group_clone = Arc::clone(&group);
                let handle = tokio::spawn(async move {
                    let mut group_guard = group_clone.lock().await;
                    group_guard.remove_member(&member_id).await
                });
                handles.push((handle, member_id));
            }
            // Wait for all removals to complete
            let mut successful_removals = 0;
            let mut failed_removals = 0;
            for (handle, member_id) in handles {
                match handle.await.unwrap() {
                    Ok(_) => {
                        successful_removals += 1;
                        debug!("Successfully removed member {:?}", member_id);
                    }
                    Err(e) => {
                        failed_removals += 1;
                        debug!("Member removal failed for {:?}: {}", member_id, e);
                    }
                }
            }
            // Verify group state
            let final_group = group.lock().await;
            let final_member_count = final_group.member_count();
            info!("Successful removals: {}, Failed: {}, Final count: {}", 
                  successful_removals, failed_removals, final_member_count);
            // Final count should be initial count minus successful removals
            let expected_count = num_members + 1 - successful_removals;
            if final_member_count != expected_count {
                return Err(anyhow::anyhow!(
                    "Final member count {} != expected {}",
                    final_member_count, expected_count
                ));
            }
            // Check that successfully removed members are inactive
            let final_member_ids = final_group.member_ids();
            let remaining_original_members = member_ids.iter()
                .filter(|id| final_member_ids.contains(id))
                .count();
            if remaining_original_members != failed_removals {
                return Err(anyhow::anyhow!(
                    "Remaining original members {} != failed removals {}",
                    remaining_original_members, failed_removals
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
    /// Test mixed concurrent operations
    async fn test_mixed_concurrent_operations(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Mixed Concurrent Operations";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let mut initial_group = MlsGroup::new(config, creator).await?;
            // Pre-populate with some members
            let initial_members = 10;
            let mut existing_member_ids = Vec::new();
            for _ in 0..initial_members {
                let member = MemberIdentity::generate();
                existing_member_ids.push(member.id);
                initial_group.add_member(&member).await?;
            }
            let group = Arc::new(Mutex::new(initial_group));
            let mut handles = Vec::new();
            let num_operations = self.config.concurrency_level.min(30);
            info!("Testing {} mixed concurrent operations", num_operations);
            // Generate new members for additions
            let new_members: Vec<_> = (0..num_operations / 2)
                .map(|_| MemberIdentity::generate())
                .collect();
            // Spawn mixed operations
            for i in 0..num_operations {
                let group_clone = Arc::clone(&group);
                
                let handle = if i % 2 == 0 && i / 2 < new_members.len() {
                    // Addition operation
                    let member = new_members[i / 2].clone();
                    tokio::spawn(async move {
                        let mut group_guard = group_clone.lock().await;
                        group_guard.add_member(&member).await.map(|_| format!("Added {:?}", member.id))
                    })
                } else {
                    // Removal operation (from existing members)
                    let member_id = existing_member_ids[i % existing_member_ids.len()];
                    tokio::spawn(async move {
                        let mut group_guard = group_clone.lock().await;
                        group_guard.remove_member(&member_id).await.map(|_| format!("Removed {:?}", member_id))
                    })
                };
                
                handles.push(handle);
            }
            // Wait for all operations
            let mut successful_ops = 0;
            let mut failed_ops = 0;
            for handle in handles {
                match handle.await.unwrap() {
                    Ok(op_desc) => {
                        successful_ops += 1;
                        debug!("Operation succeeded: {}", op_desc);
                    }
                    Err(e) => {
                        failed_ops += 1;
                        debug!("Operation failed: {}", e);
                    }
                }
            }
            // Verify group is in consistent state
            let final_group = group.lock().await;
            let final_count = final_group.member_count();
            
            info!("Mixed operations: {} successful, {} failed, final count: {}",
                  successful_ops, failed_ops, final_count);
            // Group should have at least the creator
            if final_count == 0 {
                return Err(anyhow::anyhow!("Group should not be empty after mixed operations"));
            }
            // All reported active members should actually be active
            let member_ids = final_group.member_ids();
            for member_id in &member_ids {
                if !final_group.is_member_active(member_id) {
                    return Err(anyhow::anyhow!("Member {:?} in list but not active", member_id));
                }
            }
            if member_ids.len() != final_count {
                return Err(anyhow::anyhow!("Member IDs list length {} != member count {}", member_ids.len(), final_count));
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
    /// Test concurrent message encryption
    async fn test_concurrent_message_encryption(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Message Encryption";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            let num_messages = self.config.concurrency_level.min(100);
            let mut handles = Vec::new();
            info!("Testing {} concurrent message encryptions", num_messages);
            // Generate test messages
            let messages: Vec<Vec<u8>> = (0..num_messages)
                .map(|i| format!("Test message {}", i).into_bytes())
                .collect();
            // Spawn concurrent encryption tasks
            for (i, message) in messages.iter().enumerate() {
                let group_clone = Arc::clone(&group);
                let message_clone = message.clone();
                let handle = tokio::spawn(async move {
                    group_clone.encrypt_message(&message_clone).await.map(|encrypted| (i, encrypted))
                });
                handles.push(handle);
            }
            // Wait for all encryptions
            let mut successful_encryptions = 0;
            let mut failed_encryptions = 0;
            let mut encrypted_messages = Vec::new();
            for handle in handles {
                match handle.await.unwrap() {
                    Ok((index, encrypted)) => {
                        successful_encryptions += 1;
                        encrypted_messages.push((index, encrypted));
                    }
                    Err(e) => {
                        failed_encryptions += 1;
                        debug!("Encryption failed: {}", e);
                    }
                }
            }
            info!("Encryptions: {} successful, {} failed", successful_encryptions, failed_encryptions);
            // All encryptions should succeed
            if successful_encryptions != num_messages {
                return Err(anyhow::anyhow!(
                    "Expected {} successful encryptions, got {}",
                    num_messages, successful_encryptions
                ));
            }
            // Verify encrypted messages can be decrypted
            for (original_index, encrypted) in encrypted_messages {
                let decrypted = group.decrypt_message(&encrypted).await?;
                let expected = &messages[original_index];
                
                if decrypted != *expected {
                    return Err(anyhow::anyhow!("Decryption mismatch for message {}", original_index));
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
    /// Test concurrent message decryption
    async fn test_concurrent_message_decryption(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Message Decryption";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            let num_messages = self.config.concurrency_level.min(50);
            let mut encrypted_messages = Vec::new();
            let mut original_messages = Vec::new();
            // Pre-encrypt messages
            for i in 0..num_messages {
                let message = format!("Concurrent decrypt test message {}", i).into_bytes();
                let encrypted = group.encrypt_message(&message).await?;
                encrypted_messages.push(encrypted);
                original_messages.push(message);
            }
            info!("Testing {} concurrent message decryptions", num_messages);
            let mut handles = Vec::new();
            // Spawn concurrent decryption tasks
            for (i, encrypted) in encrypted_messages.iter().enumerate() {
                let group_clone = Arc::clone(&group);
                let encrypted_clone = encrypted.clone();
                let handle = tokio::spawn(async move {
                    group_clone.decrypt_message(&encrypted_clone).await.map(|decrypted| (i, decrypted))
                });
                handles.push(handle);
            }
            // Wait for all decryptions
            let mut successful_decryptions = 0;
            let mut failed_decryptions = 0;
            for handle in handles {
                match handle.await.unwrap() {
                    Ok((index, decrypted)) => {
                        successful_decryptions += 1;
                        
                        // Verify correctness
                        if decrypted != original_messages[index] {
                            return Err(anyhow::anyhow!("Decryption content mismatch for message {}", index));
                        }
                    }
                    Err(e) => {
                        failed_decryptions += 1;
                        debug!("Decryption failed: {}", e);
                    }
                }
            }
            info!("Decryptions: {} successful, {} failed", successful_decryptions, failed_decryptions);
            // All decryptions should succeed
            if failed_decryptions > 0 {
                return Err(anyhow::anyhow!("Some concurrent decryptions failed"));
            }
            if successful_decryptions != num_messages {
                return Err(anyhow::anyhow!("Not all concurrent decryptions succeeded"));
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
    /// Test concurrent encrypt/decrypt operations
    async fn test_concurrent_encrypt_decrypt(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Encrypt/Decrypt";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(MlsGroup::new(config, creator).await?);
            let num_pairs = self.config.concurrency_level.min(50);
            let mut handles = Vec::new();
            info!("Testing {} concurrent encrypt/decrypt pairs", num_pairs);
            // Spawn concurrent encrypt-decrypt pairs
            for i in 0..num_pairs {
                let group_clone = Arc::clone(&group);
                let handle = tokio::spawn(async move {
                    let message = format!("Concurrent encrypt/decrypt message {}", i).into_bytes();
                    
                    // Encrypt
                    let encrypted = group_clone.encrypt_message(&message).await?;
                    
                    // Decrypt
                    let decrypted = group_clone.decrypt_message(&encrypted).await?;
                    
                    // Verify roundtrip
                    if decrypted == message {
                        Ok(i)
                    } else {
                        Err(anyhow::anyhow!("Roundtrip failed for message {}", i))
                    }
                });
                handles.push(handle);
            }
            // Wait for all pairs
            let mut successful_pairs = 0;
            let mut failed_pairs = 0;
            for handle in handles {
                match handle.await.unwrap() {
                    Ok(index) => {
                        successful_pairs += 1;
                        debug!("Encrypt/decrypt pair {} succeeded", index);
                    }
                    Err(e) => {
                        failed_pairs += 1;
                        debug!("Encrypt/decrypt pair failed: {}", e);
                    }
                }
            }
            info!("Encrypt/decrypt pairs: {} successful, {} failed", successful_pairs, failed_pairs);
            // All pairs should succeed
            if failed_pairs > 0 {
                return Err(anyhow::anyhow!("Some concurrent encrypt/decrypt pairs failed"));
            }
            if successful_pairs != num_pairs {
                return Err(anyhow::anyhow!("Not all concurrent pairs succeeded"));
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
    /// Test concurrent group creation
    async fn test_concurrent_group_creation(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Group Creation";
        let result = async {
            let num_groups = self.config.concurrency_level.min(20);
            let mut handles = Vec::new();
            info!("Testing {} concurrent group creations", num_groups);
            // Spawn concurrent group creation tasks
            for i in 0..num_groups {
                let handle = tokio::spawn(async move {
                    let config = GroupConfig::default();
                    let creator = MemberIdentity::generate();
                    MlsGroup::new(config, creator).await.map(|group| (i, group.group_id()))
                });
                handles.push(handle);
            }
            // Wait for all group creations
            let mut successful_creations = 0;
            let mut failed_creations = 0;
            let mut group_ids = std::collections::HashSet::new();
            for handle in handles {
                match handle.await.unwrap() {
                    Ok((index, group_id)) => {
                        successful_creations += 1;
                        
                        // Verify group ID is unique
                        if !group_ids.insert(group_id) {
                            return Err(anyhow::anyhow!("Duplicate group ID generated for group {}", index));
                        }
                    }
                    Err(e) => {
                        failed_creations += 1;
                        debug!("Group creation failed: {}", e);
                    }
                }
            }
            info!("Group creations: {} successful, {} failed", successful_creations, failed_creations);
            // All creations should succeed
            if failed_creations > 0 {
                return Err(anyhow::anyhow!("Some concurrent group creations failed"));
            }
            if successful_creations != num_groups {
                return Err(anyhow::anyhow!("Not all concurrent group creations succeeded"));
            }
            // All group IDs should be unique
            if group_ids.len() != num_groups {
                return Err(anyhow::anyhow!("Not all group IDs are unique"));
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
    /// Test concurrent epoch transitions
    async fn test_concurrent_epoch_transitions(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Epoch Transitions";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(Mutex::new(MlsGroup::new(config, creator).await?));
            let num_operations = self.config.concurrency_level.min(20);
            let mut handles = Vec::new();
            info!("Testing {} operations causing concurrent epoch transitions", num_operations);
            // Generate members for operations
            let members: Vec<_> = (0..num_operations)
                .map(|_| MemberIdentity::generate())
                .collect();
            // Spawn operations that cause epoch transitions (member additions)
            for member in members {
                let group_clone = Arc::clone(&group);
                let handle = tokio::spawn(async move {
                    let mut group_guard = group_clone.lock().await;
                    let initial_epoch = group_guard.current_epoch();
                    group_guard.add_member(&member).await.map(|_| (initial_epoch, group_guard.current_epoch()))
                });
                handles.push((handle, member.id));
            }
            // Wait for all operations
            let mut successful_ops = 0;
            let mut epoch_changes = Vec::new();
            for (handle, member_id) in handles {
                match handle.await.unwrap() {
                    Ok((before_epoch, after_epoch)) => {
                        successful_ops += 1;
                        epoch_changes.push((before_epoch, after_epoch));
                        debug!("Member {:?} added: epoch {} -> {}", member_id, before_epoch, after_epoch);
                    }
                    Err(e) => {
                        debug!("Member addition failed for {:?}: {}", member_id, e);
                    }
                }
            }
            // Verify epoch progression
            let final_group = group.lock().await;
            let final_epoch = final_group.current_epoch();
            info!("Successful operations: {}, final epoch: {}", successful_ops, final_epoch);
            // Epoch should have advanced
            if final_epoch == 0 {
                return Err(anyhow::anyhow!("Epoch should have advanced from initial value"));
            }
            // Final epoch should equal number of successful operations
            if final_epoch != successful_ops as u64 {
                return Err(anyhow::anyhow!("Final epoch {} != successful operations {}", final_epoch, successful_ops));
            }
            // Each operation should have incremented epoch by exactly 1
            for (before, after) in epoch_changes {
                if after != before + 1 {
                    return Err(anyhow::anyhow!("Epoch increment not exactly 1: {} -> {}", before, after));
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
    /// Test concurrent state queries
    async fn test_concurrent_state_queries(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent State Queries";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let creator_id = creator.id;
            let mut initial_group = MlsGroup::new(config, creator).await?;
            // Add some members
            let mut member_ids = vec![creator_id];
            for _ in 0..10 {
                let member = MemberIdentity::generate();
                member_ids.push(member.id);
                initial_group.add_member(&member).await?;
            }
            let group = Arc::new(initial_group);
            let num_queries = self.config.concurrency_level.min(100);
            let mut handles = Vec::new();
            info!("Testing {} concurrent state queries", num_queries);
            // Spawn concurrent query tasks
            for i in 0..num_queries {
                let group_clone = Arc::clone(&group);
                let member_id = member_ids[i % member_ids.len()];
                
                let handle = tokio::spawn(async move {
                    let start = Instant::now();
                    
                    // Perform various state queries
                    let member_count = group_clone.member_count();
                    let current_epoch = group_clone.current_epoch();
                    let group_id = group_clone.group_id();
                    let is_active = group_clone.is_member_active(&member_id);
                    let member_list = group_clone.member_ids();
                    let stats = group_clone.stats();
                    
                    let elapsed = start.elapsed();
                    
                    // Basic consistency checks
                    if member_count != member_list.len() {
                        return Err(anyhow::anyhow!("Member count {} != member list length {}", member_count, member_list.len()));
                    }
                    
                    if member_count == 0 {
                        return Err(anyhow::anyhow!("Member count should not be 0"));
                    }
                    
                    if group_id.0 == [0u8; 32] {
                        return Err(anyhow::anyhow!("Group ID should not be all zeros"));
                    }
                    
                    Ok((i, elapsed, member_count, current_epoch, is_active, stats.groups_active))
                });
                handles.push(handle);
            }
            // Wait for all queries
            let mut successful_queries = 0;
            let mut failed_queries = 0;
            let mut query_times = Vec::new();
            for handle in handles {
                match handle.await.unwrap() {
                    Ok((index, elapsed, count, epoch, active, stats_count)) => {
                        successful_queries += 1;
                        query_times.push(elapsed);
                        
                        debug!("Query {}: count={}, epoch={}, active={}, stats_count={}, time={:?}",
                               index, count, epoch, active, stats_count, elapsed);
                    }
                    Err(e) => {
                        failed_queries += 1;
                        debug!("Query failed: {}", e);
                    }
                }
            }
            info!("Queries: {} successful, {} failed", successful_queries, failed_queries);
            // All queries should succeed
            if failed_queries > 0 {
                return Err(anyhow::anyhow!("Some concurrent queries failed"));
            }
            // Calculate query performance stats
            if !query_times.is_empty() {
                let avg_time = query_times.iter().sum::<Duration>() / query_times.len() as u32;
                let max_time = query_times.iter().max().unwrap();
                info!("Query performance: avg={:?}, max={:?}", avg_time, max_time);
                
                // Queries should be reasonably fast
                if max_time.as_millis() > 1000 {
                    warn!("Some queries took longer than 1s: {:?}", max_time);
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
    /// Test thundering herd scenarios
    async fn test_thundering_herd_member_operations(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Thundering Herd Member Operations";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(Mutex::new(MlsGroup::new(config, creator).await?));
            let herd_size = self.config.concurrency_level.min(100);
            info!("Testing thundering herd with {} simultaneous operations", herd_size);
            // Create a semaphore to synchronize the "herd"
            let start_gate = Arc::new(Semaphore::new(0));
            let mut handles = Vec::new();
            // Spawn all tasks but have them wait at the gate
            for i in 0..herd_size {
                let group_clone = Arc::clone(&group);
                let gate_clone = Arc::clone(&start_gate);
                let member = MemberIdentity::generate();
                
                let handle = tokio::spawn(async move {
                    // Wait at the gate
                    let _permit = gate_clone.acquire().await.unwrap();
                    
                    // Now perform the operation simultaneously with all others
                    let mut group_guard = group_clone.lock().await;
                    group_guard.add_member(&member).await.map(|_| i)
                });
                handles.push(handle);
            }
            // Small delay to ensure all tasks are waiting
            tokio::time::sleep(Duration::from_millis(100)).await;
            // Release the herd all at once
            start_gate.add_permits(herd_size);
            // Wait for all operations to complete
            let mut successful = 0;
            let mut failed = 0;
            for handle in handles {
                match handle.await.unwrap() {
                    Ok(index) => {
                        successful += 1;
                        debug!("Thundering herd operation {} succeeded", index);
                    }
                    Err(e) => {
                        failed += 1;
                        debug!("Thundering herd operation failed: {}", e);
                    }
                }
            }
            info!("Thundering herd results: {} successful, {} failed", successful, failed);
            // Verify group is in consistent state
            let final_group = group.lock().await;
            let final_count = final_group.member_count();
            
            // Should have creator + successful additions
            if final_count != successful + 1 {
                return Err(anyhow::anyhow!(
                    "Final count {} != successful + 1 ({})",
                    final_count, successful + 1
                ));
            }
            // At least some operations should succeed even under contention
            if successful == 0 {
                return Err(anyhow::anyhow!("No operations succeeded in thundering herd"));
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
    /// Test concurrent group modifications
    async fn test_concurrent_group_modifications(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Group Modifications";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(RwLock::new(MlsGroup::new(config, creator).await?));
            let num_modifiers = 5;
            let operations_per_modifier = 10;
            let mut handles = Vec::new();
            info!("Testing {} concurrent modifiers with {} operations each", 
                  num_modifiers, operations_per_modifier);
            // Spawn multiple concurrent group modifiers
            for modifier_id in 0..num_modifiers {
                let group_clone = Arc::clone(&group);
                
                let handle = tokio::spawn(async move {
                    let mut operations_completed = 0;
                    let mut members_added = Vec::new();
                    
                    for op_id in 0..operations_per_modifier {
                        // Alternate between add and remove operations
                        if op_id % 2 == 0 || members_added.is_empty() {
                            // Add operation
                            let member = MemberIdentity::generate();
                            let member_id = member.id;
                            
                            let mut group_guard = group_clone.write().await;
                            match group_guard.add_member(&member).await {
                                Ok(_) => {
                                    members_added.push(member_id);
                                    operations_completed += 1;
                                    debug!("Modifier {} added member {:?}", modifier_id, member_id);
                                }
                                Err(e) => {
                                    debug!("Modifier {} add failed: {}", modifier_id, e);
                                }
                            }
                        } else {
                            // Remove operation
                            if let Some(member_id) = members_added.pop() {
                                let mut group_guard = group_clone.write().await;
                                match group_guard.remove_member(&member_id).await {
                                    Ok(_) => {
                                        operations_completed += 1;
                                        debug!("Modifier {} removed member {:?}", modifier_id, member_id);
                                    }
                                    Err(e) => {
                                        debug!("Modifier {} remove failed: {}", modifier_id, e);
                                        // Put member back if removal failed
                                        members_added.push(member_id);
                                    }
                                }
                            }
                        }
                        
                        // Small delay to allow interleaving
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                    
                    Ok((modifier_id, operations_completed, members_added.len()))
                });
                handles.push(handle);
            }
            // Wait for all modifiers to complete
            let mut total_operations = 0;
            let mut total_remaining_members = 0;
            for handle in handles {
                match handle.await.unwrap() {
                    Ok((modifier_id, ops_completed, remaining_members)) => {
                        total_operations += ops_completed;
                        total_remaining_members += remaining_members;
                        debug!("Modifier {} completed {} operations, {} remaining members",
                               modifier_id, ops_completed, remaining_members);
                    }
                    Err(e) => {
                        error!("Modifier task failed: {}", e);
                    }
                }
            }
            // Verify final group state
            let final_group = group.read().await;
            let final_count = final_group.member_count();
            let final_epoch = final_group.current_epoch();
            info!("Concurrent modifications complete: {} total operations, final count: {}, final epoch: {}",
                  total_operations, final_count, final_epoch);
            // Group should be in consistent state
            if final_count == 0 {
                return Err(anyhow::anyhow!("Group should not be empty after concurrent modifications"));
            }
            // Epoch should reflect the operations performed
            if final_epoch == 0 {
                return Err(anyhow::anyhow!("Epoch should have advanced"));
            }
            // All listed members should be active
            let member_ids = final_group.member_ids();
            for member_id in &member_ids {
                if !final_group.is_member_active(member_id) {
                    return Err(anyhow::anyhow!("Member {:?} in list but not active", member_id));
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
    /// Test race condition detection
    async fn test_race_condition_detection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Race Condition Detection";
        let result = async {
            // This test tries to detect potential race conditions by performing
            // operations that might interfere with each other
            
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(Mutex::new(MlsGroup::new(config, creator).await?));
            let test_member = MemberIdentity::generate();
            let member_id = test_member.id;
            // First add the member
            {
                let mut group_guard = group.lock().await;
                group_guard.add_member(&test_member).await?;
            }
            let num_racers = 20;
            let mut handles = Vec::new();
            info!("Testing race condition detection with {} concurrent operations", num_racers);
            // Spawn operations that might race on the same member
            for i in 0..num_racers {
                let group_clone = Arc::clone(&group);
                let test_member_id = member_id;
                
                let handle = tokio::spawn(async move {
                    if i % 3 == 0 {
                        // Query operations
                        let group_guard = group_clone.lock().await;
                        let is_active = group_guard.is_member_active(&test_member_id);
                        let member_count = group_guard.member_count();
                        drop(group_guard);
                        Ok(format!("Query {}: active={}, count={}", i, is_active, member_count))
                    } else if i % 3 == 1 {
                        // Remove operation
                        let mut group_guard = group_clone.lock().await;
                        match group_guard.remove_member(&test_member_id).await {
                            Ok(_) => Ok(format!("Remove {} succeeded", i)),
                            Err(e) => Ok(format!("Remove {} failed: {}", i, e)),
                        }
                    } else {
                        // Re-add operation (might fail if member exists)
                        let new_member = MemberIdentity { 
                            id: test_member_id,
                            key_package: KeyPackage::new(
                                KeyPair::generate(CipherSuite::default()),
                                Credential::new_basic(test_member_id, None),
                            )?,
                        };
                        let mut group_guard = group_clone.lock().await;
                        match group_guard.add_member(&new_member).await {
                            Ok(_) => Ok(format!("Add {} succeeded", i)),
                            Err(e) => Ok(format!("Add {} failed: {}", i, e)),
                        }
                    }
                });
                handles.push(handle);
            }
            // Wait for all racers
            let mut results = Vec::new();
            let mut failures = 0;
            for handle in handles {
                match handle.await.unwrap() {
                    Ok(result_msg) => {
                        results.push(result_msg.clone());
                        debug!("{}", result_msg);
                    }
                    Err(e) => {
                        failures += 1;
                        debug!("Race operation failed: {}", e);
                    }
                }
            }
            // Verify final state is consistent
            let final_group = group.lock().await;
            let final_count = final_group.member_count();
            let is_member_active = final_group.is_member_active(&member_id);
            info!("Race test complete: {} results, {} failures, final count: {}, member active: {}",
                  results.len(), failures, final_count, is_member_active);
            // Group should be in a valid consistent state
            if final_count == 0 {
                return Err(anyhow::anyhow!("Group should not be empty"));
            }
            // Member status should be consistent with member list
            let member_ids = final_group.member_ids();
            let in_list = member_ids.contains(&member_id);
            
            if is_member_active != in_list {
                return Err(anyhow::anyhow!(
                    "Member active status ({}) inconsistent with member list ({})",
                    is_member_active, in_list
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
    /// Test concurrent error scenarios
    async fn test_concurrent_error_scenarios(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Error Scenarios";
        let result = async {
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(Mutex::new(MlsGroup::new(config, creator).await?));
            let num_operations = self.config.concurrency_level.min(30);
            let mut handles = Vec::new();
            info!("Testing {} concurrent operations with expected errors", num_operations);
            // Spawn operations that should mostly fail
            for i in 0..num_operations {
                let group_clone = Arc::clone(&group);
                
                let handle = tokio::spawn(async move {
                    if i % 3 == 0 {
                        // Try to remove non-existent member
                        let fake_id = MemberId::generate();
                        let mut group_guard = group_clone.lock().await;
                        group_guard.remove_member(&fake_id).await.map(|_| "Unexpected success".to_string())
                    } else if i % 3 == 1 {
                        // Try to query non-existent member (this should not error)
                        let fake_id = MemberId::generate();
                        let group_guard = group_clone.lock().await;
                        let is_active = group_guard.is_member_active(&fake_id);
                        drop(group_guard);
                        if is_active {
                            Err(anyhow::anyhow!("Non-existent member should not be active"))
                        } else {
                            Ok("Query succeeded correctly".to_string())
                        }
                    } else {
                        // Normal operation that should succeed
                        let member = MemberIdentity::generate();
                        let mut group_guard = group_clone.lock().await;
                        group_guard.add_member(&member).await.map(|_| "Add succeeded".to_string())
                    }
                });
                handles.push(handle);
            }
            // Wait for all operations
            let mut successful = 0;
            let mut expected_failures = 0;
            let mut unexpected_results = 0;
            for (i, handle) in handles.into_iter().enumerate() {
                match handle.await.unwrap() {
                    Ok(msg) => {
                        if i % 3 == 0 {
                            // Remove operations should typically fail
                            unexpected_results += 1;
                            warn!("Unexpected success in remove operation: {}", msg);
                        } else {
                            successful += 1;
                            debug!("Operation {} succeeded: {}", i, msg);
                        }
                    }
                    Err(e) => {
                        if i % 3 == 0 {
                            // Remove operations expected to fail
                            expected_failures += 1;
                            debug!("Operation {} failed as expected: {}", i, e);
                        } else {
                            unexpected_results += 1;
                            warn!("Unexpected failure in operation {}: {}", i, e);
                        }
                    }
                }
            }
            info!("Error scenario results: {} successful, {} expected failures, {} unexpected",
                  successful, expected_failures, unexpected_results);
            // Verify group is still in consistent state despite errors
            let final_group = group.lock().await;
            let final_count = final_group.member_count();
            
            if final_count == 0 {
                return Err(anyhow::anyhow!("Group should not be empty after error scenarios"));
            }
            // Should have at least creator + successful additions
            if final_count < 1 {
                return Err(anyhow::anyhow!("Group should have at least creator"));
            }
            // Most remove operations should have failed
            if expected_failures == 0 && num_operations >= 10 {
                warn!("Expected some remove operations to fail, but none did");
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
    /// Test concurrent resource exhaustion scenarios
    async fn test_concurrent_resource_exhaustion(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Resource Exhaustion";
        let result = async {
            // Test behavior under resource pressure
            let config = GroupConfig::default();
            let creator = MemberIdentity::generate();
            let group = Arc::new(Mutex::new(MlsGroup::new(config, creator).await?));
            // Use a large number of concurrent operations to stress the system
            let stress_level = self.config.concurrency_level.min(200);
            let mut handles = Vec::new();
            info!("Testing resource exhaustion with {} concurrent operations", stress_level);
            // Spawn high number of concurrent operations
            for i in 0..stress_level {
                let group_clone = Arc::clone(&group);
                
                let handle = tokio::spawn(async move {
                    let operation_start = Instant::now();
                    
                    // Perform both expensive and cheap operations
                    if i % 5 == 0 {
                        // Expensive operation: message encryption
                        let large_message = vec![42u8; 10000]; // 10KB message
                        let group_guard = group_clone.lock().await;
                        let result = group_guard.encrypt_message(&large_message).await;
                        drop(group_guard);
                        result.map(|_| ("encrypt", operation_start.elapsed()))
                    } else if i % 5 == 1 {
                        // Member addition
                        let member = MemberIdentity::generate();
                        let mut group_guard = group_clone.lock().await;
                        let result = group_guard.add_member(&member).await;
                        drop(group_guard);
                        result.map(|_| ("add", operation_start.elapsed()))
                    } else {
                        // Cheap operation: state query
                        let group_guard = group_clone.lock().await;
                        let _count = group_guard.member_count();
                        let _epoch = group_guard.current_epoch();
                        let _stats = group_guard.stats();
                        drop(group_guard);
                        Ok(("query", operation_start.elapsed()))
                    }
                });
                handles.push((handle, i));
            }
            // Wait for operations with timeout
            let timeout_duration = Duration::from_secs(30);
            let mut successful = 0;
            let mut failed = 0;
            let mut timed_out = 0;
            let mut operation_times = Vec::new();
            for (handle, op_id) in handles {
                match tokio::time::timeout(timeout_duration, handle).await {
                    Ok(Ok(Ok((op_type, duration)))) => {
                        successful += 1;
                        operation_times.push(duration);
                        debug!("Operation {} ({}) completed in {:?}", op_id, op_type, duration);
                    }
                    Ok(Ok(Err(e))) => {
                        failed += 1;
                        debug!("Operation {} failed: {}", op_id, e);
                    }
                    Ok(Err(e)) => {
                        failed += 1;
                        debug!("Operation {} task failed: {}", op_id, e);
                    }
                    Err(_) => {
                        timed_out += 1;
                        warn!("Operation {} timed out", op_id);
                    }
                }
            }
            info!("Resource exhaustion results: {} successful, {} failed, {} timed out",
                  successful, failed, timed_out);
            // Calculate performance under stress
            if !operation_times.is_empty() {
                let avg_time = operation_times.iter().sum::<Duration>() / operation_times.len() as u32;
                let max_time = operation_times.iter().max().unwrap();
                let min_time = operation_times.iter().min().unwrap();
                
                info!("Operation times: avg={:?}, min={:?}, max={:?}", avg_time, min_time, max_time);
                
                // Under stress, some operations may take longer but should not exceed reasonable limits
                if max_time.as_secs() > 10 {
                    warn!("Some operations took very long under stress: {:?}", max_time);
                }
            }
            // System should remain responsive (at least some operations succeed)
            if successful == 0 {
                return Err(anyhow::anyhow!("System completely unresponsive under stress"));
            }
            // Verify group is still in consistent state
            let final_group = group.lock().await;
            let final_count = final_group.member_count();
            
            if final_count == 0 {
                return Err(anyhow::anyhow!("Group corrupted during resource exhaustion"));
            }
            // Most operations should complete within reasonable time
            let completion_rate = successful as f64 / stress_level as f64;
            if completion_rate < 0.5 && timed_out > stress_level / 2 {
                warn!("Low completion rate under stress: {:.2}%", completion_rate * 100.0);
            }
            info!("System maintained {:.2}% operation success rate under stress", completion_rate * 100.0);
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
