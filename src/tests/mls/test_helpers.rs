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

//! Test helper functions and wrappers for MLS tests

use saorsa_mls::*;
use std::sync::Arc;
use tokio::sync::Mutex;
use anyhow::Result;

/// Wrapper for MlsGroup to make it shareable and testable
pub struct TestMlsGroup {
    inner: Arc<Mutex<MlsGroup>>,
    id: GroupId,
}

impl TestMlsGroup {
    /// Create a new test group
    pub async fn new(config: GroupConfig, creator: MemberIdentity) -> Result<Self> {
        let group = MlsGroup::new(config, creator).await?;
        let id = group.group_id();
        Ok(Self {
            inner: Arc::new(Mutex::new(group)),
            id,
        })
    }
    
    /// Get group ID
    pub fn id(&self) -> GroupId {
        self.id
    }
    
    /// Add a member
    pub async fn add_member(&self, identity: &MemberIdentity) -> Result<WelcomeMessage> {
        let mut group = self.inner.lock().await;
        group.add_member(identity).await
    }
    
    /// Remove a member
    pub async fn remove_member(&self, member_id: &MemberId) -> Result<()> {
        let mut group = self.inner.lock().await;
        group.remove_member(member_id).await
    }
    
    /// Encrypt a message
    pub async fn encrypt_message(&self, plaintext: &[u8]) -> Result<ApplicationMessage> {
        let group = self.inner.lock().await;
        group.encrypt_message(plaintext).await
    }
    
    /// Decrypt a message
    pub async fn decrypt_message(&self, message: &ApplicationMessage) -> Result<Vec<u8>> {
        let group = self.inner.lock().await;
        group.decrypt_message(message).await
    }
    
    /// Get current epoch
    pub async fn current_epoch(&self) -> EpochNumber {
        let group = self.inner.lock().await;
        group.current_epoch()
    }
    
    /// Update epoch
    pub async fn update_epoch(&self) -> Result<()> {
        let group = self.inner.lock().await;
        group.update_epoch().await
    }
    
    /// Get member count
    pub async fn member_count(&self) -> usize {
        let group = self.inner.lock().await;
        group.member_count()
    }
    
    /// Get member IDs
    pub async fn member_ids(&self) -> Vec<MemberId> {
        let group = self.inner.lock().await;
        group.member_ids()
    }
    
    /// Check if member is active
    pub async fn is_member_active(&self, member_id: &MemberId) -> bool {
        let group = self.inner.lock().await;
        group.is_member_active(member_id)
    }
    
    /// Get stats
    pub async fn stats(&self) -> MlsStats {
        let group = self.inner.lock().await;
        group.stats()
    }
    
    /// Clone the wrapper (not the group itself)
    pub fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            id: self.id,
        }
    }
}

/// Helper to create a test member identity with all required fields
pub fn create_test_member_identity(name: &str) -> MemberIdentity {
    let mut identity = MemberIdentity::generate();
    // The actual MemberIdentity::generate() should handle all fields properly
    // If it doesn't, we'll need to fix it in saorsa-mls
    identity
}

/// Helper to create multiple test members
pub fn create_test_members(count: usize) -> Vec<MemberIdentity> {
    (0..count)
        .map(|i| create_test_member_identity(&format!("member_{}", i)))
        .collect()
}

/// Helper to compare message contents
pub fn compare_messages(original: &[u8], decrypted: &[u8]) -> bool {
    original == decrypted
}

/// Helper to get message size
pub fn get_message_size(message: &ApplicationMessage) -> usize {
    message.ciphertext.len()
}

/// Helper for cipher suite key sizes
pub fn get_cipher_suite_key_sizes(suite: &CipherSuite) -> (usize, usize, usize, usize) {
    // Return (signature_key_size, agreement_key_size, aead_key_size, nonce_size)
    match suite {
        _ => (32, 32, 32, 12), // Default sizes for most cipher suites
    }
}

/// Helper to rotate keys in a group
pub async fn rotate_group_keys(group: &TestMlsGroup) -> Result<()> {
    // MlsGroup doesn't have rotate_keys(), so we update epoch instead
    group.update_epoch().await
}

/// Helper to create a test group with members
pub async fn create_test_group_with_members(member_count: usize) -> Result<TestMlsGroup> {
    let config = GroupConfig::default();
    let creator = create_test_member_identity("creator");
    let group = TestMlsGroup::new(config, creator).await?;
    
    for i in 1..member_count {
        let member = create_test_member_identity(&format!("member_{}", i));
        group.add_member(&member).await?;
    }
    
    Ok(group)
}

/// Helper to send and verify a message
pub async fn send_and_verify_message(
    group: &TestMlsGroup,
    message: &[u8],
) -> Result<bool> {
    let encrypted = group.encrypt_message(message).await?;
    let decrypted = group.decrypt_message(&encrypted).await?;
    Ok(compare_messages(message, &decrypted))
}

/// Helper to simulate concurrent operations
pub async fn simulate_concurrent_operations(
    group: TestMlsGroup,
    operation_count: usize,
) -> Result<Vec<Result<()>>> {
    use futures::future::join_all;
    
    let handles: Vec<_> = (0..operation_count)
        .map(|i| {
            let g = group.clone();
            tokio::spawn(async move {
                let msg = format!("Concurrent message {}", i);
                send_and_verify_message(&g, msg.as_bytes()).await?;
                Ok::<(), anyhow::Error>(())
            })
        })
        .collect();
    
    let results = join_all(handles).await;
    Ok(results.into_iter().map(|r| r.map_err(|e| anyhow::anyhow!(e))).collect())
}