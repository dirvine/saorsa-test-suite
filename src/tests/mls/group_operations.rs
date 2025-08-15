// Copyright 2024 Saorsa Labs Limited
//
// This software is dual-licensed under:
// - GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)
// - Commercial License

//! Group operations tests for MLS implementation - FIXED VERSION

use crate::tests::mls::test_helpers::*;
use crate::utils::{TestContext, VerificationResult};
use anyhow::{Context, Result};
use saorsa_mls::*;
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};
use tracing::{debug, error, info, warn};

/// Group operations test coordinator
pub struct GroupOperationsTester {
    config: super::MlsTestConfig,
    test_results: Vec<VerificationResult>,
}

impl GroupOperationsTester {
    pub fn new(config: &super::MlsTestConfig) -> Self {
        Self {
            config: config.clone(),
            test_results: Vec::new(),
        }
    }
    
    pub async fn run_all_tests(&mut self, _ctx: &TestContext) -> Result<Vec<VerificationResult>> {
        info!("🧪 Running group operations tests...");
        let start_time = Instant::now();
        
        // Test 1: Basic group creation
        self.test_group_creation().await?;
        
        // Test 2: Member addition
        self.test_member_addition().await?;
        
        // Test 3: Member removal
        self.test_member_removal().await?;
        
        // Test 4: Multiple member operations
        self.test_multiple_operations().await?;
        
        // Test 5: Large group operations (if configured)
        if self.config.max_members >= 100 {
            self.test_large_group_operations().await?;
        }
        
        // Test 6: Concurrent member operations
        self.test_concurrent_operations().await?;
        
        let duration = start_time.elapsed();
        info!("✅ Group operations tests completed in {:.2}s", duration.as_secs_f64());
        
        Ok(self.test_results.clone())
    }
    
    async fn test_group_creation(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Group Creation";
        
        let result = async {
            let config = GroupConfig::default();
            let creator = create_test_member_identity("creator");
            let creator_id = creator.id;
            
            let group = TestMlsGroup::new(config, creator).await?;
            
            // Verify group state
            if group.current_epoch().await != 0 {
                return Err(anyhow::anyhow!("New group should start at epoch 0"));
            }
            
            if group.member_count().await != 1 {
                return Err(anyhow::anyhow!("New group should have 1 member"));
            }
            
            if !group.is_member_active(&creator_id).await {
                return Err(anyhow::anyhow!("Creator should be active member"));
            }
            
            // Test that group ID is valid
            let group_id = group.id();
            if group_id.0 == [0u8; 32] {
                return Err(anyhow::anyhow!("Group ID should not be all zeros"));
            }
            
            Ok(())
        }.await;
        
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now(),
        });
        
        Ok(())
    }
    
    async fn test_member_addition(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Member Addition";
        
        let result = async {
            let group = create_test_group_with_members(1).await?;
            let initial_count = group.member_count().await;
            
            // Add new member
            let new_member = create_test_member_identity("new_member");
            let new_member_id = new_member.id;
            let _welcome = group.add_member(&new_member).await?;
            
            // Verify member was added
            if group.member_count().await != initial_count + 1 {
                return Err(anyhow::anyhow!("Member count should increase by 1"));
            }
            
            if !group.is_member_active(&new_member_id).await {
                return Err(anyhow::anyhow!("New member should be active"));
            }
            
            // Verify epoch advanced
            if group.current_epoch().await == 0 {
                return Err(anyhow::anyhow!("Epoch should advance after member addition"));
            }
            
            Ok(())
        }.await;
        
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now(),
        });
        
        Ok(())
    }
    
    async fn test_member_removal(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Member Removal";
        
        let result = async {
            let group = create_test_group_with_members(3).await?;
            let member_ids = group.member_ids().await;
            let initial_count = group.member_count().await;
            
            // Remove a member (not the creator)
            let member_to_remove = member_ids[1];
            group.remove_member(&member_to_remove).await?;
            
            // Verify member was removed
            if group.member_count().await != initial_count - 1 {
                return Err(anyhow::anyhow!("Member count should decrease by 1"));
            }
            
            if group.is_member_active(&member_to_remove).await {
                return Err(anyhow::anyhow!("Removed member should not be active"));
            }
            
            Ok(())
        }.await;
        
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now(),
        });
        
        Ok(())
    }
    
    async fn test_multiple_operations(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Multiple Operations";
        
        let result = async {
            let group = create_test_group_with_members(1).await?;
            
            // Add 5 members
            for i in 1..=5 {
                let member = create_test_member_identity(&format!("member_{}", i));
                group.add_member(&member).await?;
            }
            
            if group.member_count().await != 6 {
                return Err(anyhow::anyhow!("Should have 6 members after additions"));
            }
            
            // Remove 2 members
            let member_ids = group.member_ids().await;
            group.remove_member(&member_ids[1]).await?;
            group.remove_member(&member_ids[2]).await?;
            
            if group.member_count().await != 4 {
                return Err(anyhow::anyhow!("Should have 4 members after removals"));
            }
            
            // Test messaging still works
            let message = b"Test after operations";
            let success = send_and_verify_message(&group, message).await?;
            
            if !success {
                return Err(anyhow::anyhow!("Message verification failed after operations"));
            }
            
            Ok(())
        }.await;
        
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now(),
        });
        
        Ok(())
    }
    
    async fn test_large_group_operations(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Large Group Operations";
        
        let result = async {
            let member_count = 100;
            let group = create_test_group_with_members(member_count).await?;
            
            if group.member_count().await != member_count {
                return Err(anyhow::anyhow!("Large group should have {} members", member_count));
            }
            
            // Test message in large group
            let message = b"Message to large group";
            let success = send_and_verify_message(&group, message).await?;
            
            if !success {
                return Err(anyhow::anyhow!("Message verification failed in large group"));
            }
            
            // Test key rotation in large group
            rotate_group_keys(&group).await?;
            
            // Test message after key rotation
            let message2 = b"Message after key rotation";
            let success2 = send_and_verify_message(&group, message2).await?;
            
            if !success2 {
                return Err(anyhow::anyhow!("Message failed after key rotation"));
            }
            
            Ok(())
        }.await;
        
        self.test_results.push(VerificationResult {
            name: test_name.to_string(),
            success: result.is_ok(),
            error_message: result.err().map(|e| e.to_string()).unwrap_or_default(),
            duration: start_time.elapsed(),
            metadata: HashMap::new(),
            timestamp: SystemTime::now(),
        });
        
        Ok(())
    }
    
    async fn test_concurrent_operations(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Concurrent Operations";
        
        let result = async {
            let group = create_test_group_with_members(5).await?;
            
            // Simulate concurrent message sending
            let results = simulate_concurrent_operations(group.clone(), 10).await?;
            
            // Check all operations succeeded
            for result in results {
                if let Err(e) = result {
                    return Err(anyhow::anyhow!("Concurrent operation failed: {}", e));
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
            timestamp: SystemTime::now(),
        });
        
        Ok(())
    }
}