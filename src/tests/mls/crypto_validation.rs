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

//! Cryptographic validation tests for MLS implementation
//!
//! This module implements property-based tests for all cryptographic primitives
//! used in the MLS protocol, ensuring mathematical correctness and security properties.
use std::collections::HashMap;
use std::time::SystemTime;
use crate::utils::{TestContext, VerificationResult};
use anyhow::Result;
use proptest::prelude::*;
use saorsa_mls::crypto::*;
use saorsa_mls::{CipherSuite, KeyPair, Hash, AeadCipher};
use std::time::Instant;
use tracing::info;
/// Cryptographic validation test coordinator
pub struct CryptoValidator {
    config: super::MlsTestConfig,
    test_results: Vec<VerificationResult>,
}
impl CryptoValidator {
    pub fn new(config: &super::MlsTestConfig) -> Self {
        Self {
            config: config.clone(),
            test_results: Vec::new(),
        }
    }
    /// Run all cryptographic validation tests
    pub async fn run_all_tests(&mut self, ctx: &TestContext) -> Result<Vec<VerificationResult>> {
        info!("🔒 Starting cryptographic validation tests");
        let start_time = Instant::now();
        // Phase 1: Ed25519 signature validation
        self.test_ed25519_signature_correctness().await?;
        self.test_ed25519_signature_uniqueness().await?;
        self.test_ed25519_signature_tampering_detection().await?;
        // Phase 2: X25519 key agreement validation
        self.test_x25519_key_agreement_correctness().await?;
        self.test_x25519_key_agreement_symmetry().await?;
        self.test_x25519_public_key_derivation().await?;
        // Phase 3: ChaCha20Poly1305 AEAD validation
        self.test_chacha20poly1305_encryption_correctness().await?;
        self.test_chacha20poly1305_authentication().await?;
        self.test_chacha20poly1305_nonce_sensitivity().await?;
        // Phase 4: BLAKE3 hash validation
        self.test_blake3_determinism().await?;
        self.test_blake3_avalanche_effect().await?;
        self.test_blake3_collision_resistance().await?;
        // Phase 5: Key derivation validation
        self.test_key_schedule_determinism().await?;
        self.test_key_schedule_independence().await?;
        self.test_key_schedule_entropy().await?;
        // Phase 6: Cipher suite integration
        self.test_cipher_suite_compatibility().await?;
        self.test_cipher_suite_key_sizes().await?;
        // Phase 7: Property-based security tests
        if self.config.enable_property_tests {
            self.run_property_based_tests().await?;
        }
        let duration = start_time.elapsed();
        info!("✅ Cryptographic validation completed in {:.2}s", duration.as_secs_f64());
        Ok(self.test_results.clone())
    }
    /// Test Ed25519 signature correctness
    async fn test_ed25519_signature_correctness(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Ed25519 Signature Correctness";
        let result = async {
            for _ in 0..100 {
                let keypair = KeyPair::generate(CipherSuite::default());
                let message = random_bytes(256);
                
                // Sign message
                let signature = keypair.sign(&message)?;
                
                // Verify signature
                let is_valid = keypair.verify(&message, &signature)?;
                if !is_valid {
                    return Err(anyhow::anyhow!("Valid signature rejected"));
                }
                // Test invalid message rejection
                let mut invalid_message = message.clone();
                invalid_message[0] ^= 1;
                let is_invalid = keypair.verify(&invalid_message, &signature)?;
                if is_invalid {
                    return Err(anyhow::anyhow!("Invalid signature accepted"));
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
    /// Test Ed25519 signature uniqueness (probabilistic)
    async fn test_ed25519_signature_uniqueness(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Ed25519 Signature Uniqueness";
        let result = async {
            let keypair = KeyPair::generate(CipherSuite::default());
            let message = random_bytes(128);
            let mut signatures = std::collections::HashSet::new();
            // Generate multiple signatures of the same message
            for _ in 0..50 {
                let signature = keypair.sign(&message)?;
                let signature_bytes = signature.to_bytes();
                
                // Ed25519 is deterministic, so signatures should be identical
                if signatures.is_empty() {
                    signatures.insert(signature_bytes);
                } else {
                    let expected_sig = signatures.iter().next().unwrap();
                    if &signature_bytes != expected_sig {
                        return Err(anyhow::anyhow!("Ed25519 signatures not deterministic"));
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
    /// Test Ed25519 signature tampering detection
    async fn test_ed25519_signature_tampering_detection(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Ed25519 Tampering Detection";
        let result = async {
            let keypair = KeyPair::generate(CipherSuite::default());
            let message = random_bytes(256);
            let signature = keypair.sign(&message)?;
            let mut signature_bytes = signature.to_bytes();
            // Test all single-bit flips
            for byte_idx in 0..signature_bytes.len() {
                for bit_idx in 0..8 {
                    let original_byte = signature_bytes[byte_idx];
                    signature_bytes[byte_idx] ^= 1 << bit_idx;
                    let tampered_signature = ed25519_dalek::Signature::from_bytes(&signature_bytes);
                    let is_valid = keypair.verify(&message, &tampered_signature)?;
                    
                    if is_valid {
                        return Err(anyhow::anyhow!(
                            "Tampered signature accepted (byte {}, bit {})",
                            byte_idx, bit_idx
                        ));
                    }
                    // Restore original byte
                    signature_bytes[byte_idx] = original_byte;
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
    /// Test X25519 key agreement correctness
    async fn test_x25519_key_agreement_correctness(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "X25519 Key Agreement Correctness";
        let result = async {
            for _ in 0..100 {
                let alice_keypair = KeyPair::generate(CipherSuite::default());
                let bob_keypair = KeyPair::generate(CipherSuite::default());
                let alice_public = alice_keypair.public_key();
                let bob_public = bob_keypair.public_key();
                // Perform key agreement from both sides
                let alice_shared = alice_keypair.key_agreement(&bob_public)?;
                let bob_shared = bob_keypair.key_agreement(&alice_public)?;
                if alice_shared != bob_shared {
                    return Err(anyhow::anyhow!("X25519 key agreement asymmetric"));
                }
                // Ensure shared secret is not all zeros
                if alice_shared.iter().all(|&b| b == 0) {
                    return Err(anyhow::anyhow!("X25519 produced all-zero shared secret"));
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
    /// Test X25519 key agreement symmetry
    async fn test_x25519_key_agreement_symmetry(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "X25519 Key Agreement Symmetry";
        let result = async {
            let alice_keypair = KeyPair::generate(CipherSuite::default());
            let bob_keypair = KeyPair::generate(CipherSuite::default());
            let charlie_keypair = KeyPair::generate(CipherSuite::default());
            // A->B should equal B->A
            let ab_shared = alice_keypair.key_agreement(&bob_keypair.public_key())?;
            let ba_shared = bob_keypair.key_agreement(&alice_keypair.public_key())?;
            if ab_shared != ba_shared {
                return Err(anyhow::anyhow!("X25519 not symmetric: A->B != B->A"));
            }
            // A->B should not equal A->C
            let ac_shared = alice_keypair.key_agreement(&charlie_keypair.public_key())?;
            if ab_shared == ac_shared {
                return Err(anyhow::anyhow!("X25519 not unique: A->B == A->C"));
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
    /// Test X25519 public key derivation
    async fn test_x25519_public_key_derivation(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "X25519 Public Key Derivation";
        let result = async {
            for _ in 0..50 {
                let keypair1 = KeyPair::generate(CipherSuite::default());
                let keypair2 = KeyPair::generate(CipherSuite::default());
                let public1 = keypair1.public_key();
                let public2 = keypair2.public_key();
                // Public keys should be different
                if public1 == public2 {
                    return Err(anyhow::anyhow!("X25519 generated identical public keys"));
                }
                // Public keys should not be all zeros
                if public1.as_bytes().iter().all(|&b| b == 0) {
                    return Err(anyhow::anyhow!("X25519 generated all-zero public key"));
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
    /// Test ChaCha20Poly1305 encryption correctness
    async fn test_chacha20poly1305_encryption_correctness(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "ChaCha20Poly1305 Encryption Correctness";
        let result = async {
            for _ in 0..100 {
                let key = random_bytes(32);
                let nonce = random_bytes(12);
                let plaintext = random_bytes(rand::random::<usize>() % 1000 + 1);
                let aad = random_bytes(rand::random::<usize>() % 100);
                let cipher = AeadCipher::new(key.clone(), CipherSuite::default())?;
                
                // Encrypt
                let ciphertext = cipher.encrypt(&nonce, &plaintext, &aad)?;
                
                // Decrypt
                let decrypted = cipher.decrypt(&nonce, &ciphertext, &aad)?;
                
                if decrypted != plaintext {
                    return Err(anyhow::anyhow!("ChaCha20Poly1305 decryption mismatch"));
                }
                // Verify ciphertext is different from plaintext
                if ciphertext[..plaintext.len()] == plaintext {
                    return Err(anyhow::anyhow!("ChaCha20Poly1305 did not encrypt"));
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
    /// Test ChaCha20Poly1305 authentication
    async fn test_chacha20poly1305_authentication(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "ChaCha20Poly1305 Authentication";
        let result = async {
            let key = random_bytes(32);
            let nonce = random_bytes(12);
            let plaintext = random_bytes(256);
            let aad = random_bytes(32);
            let cipher = AeadCipher::new(key, CipherSuite::default())?;
            let ciphertext = cipher.encrypt(&nonce, &plaintext, &aad)?;
            // Test tampering with ciphertext
            for i in 0..std::cmp::min(ciphertext.len(), 50) {
                let mut tampered_ciphertext = ciphertext.clone();
                tampered_ciphertext[i] ^= 1;
                let decrypt_result = cipher.decrypt(&nonce, &tampered_ciphertext, &aad);
                if decrypt_result.is_ok() {
                    return Err(anyhow::anyhow!("ChaCha20Poly1305 accepted tampered ciphertext"));
                }
            }
            // Test tampering with AAD
            let mut tampered_aad = aad.clone();
            if !tampered_aad.is_empty() {
                tampered_aad[0] ^= 1;
                let decrypt_result = cipher.decrypt(&nonce, &ciphertext, &tampered_aad);
                if decrypt_result.is_ok() {
                    return Err(anyhow::anyhow!("ChaCha20Poly1305 accepted tampered AAD"));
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
    /// Test ChaCha20Poly1305 nonce sensitivity
    async fn test_chacha20poly1305_nonce_sensitivity(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "ChaCha20Poly1305 Nonce Sensitivity";
        let result = async {
            let key = random_bytes(32);
            let plaintext = random_bytes(256);
            let aad = random_bytes(32);
            let cipher = AeadCipher::new(key, CipherSuite::default())?;
            let mut ciphertexts = std::collections::HashSet::new();
            // Encrypt same plaintext with different nonces
            for _ in 0..50 {
                let nonce = random_bytes(12);
                let ciphertext = cipher.encrypt(&nonce, &plaintext, &aad)?;
                
                if !ciphertexts.insert(ciphertext.clone()) {
                    return Err(anyhow::anyhow!("ChaCha20Poly1305 produced identical ciphertexts"));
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
    /// Test BLAKE3 determinism
    async fn test_blake3_determinism(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "BLAKE3 Determinism";
        let result = async {
            let hash_fn = Hash::new(CipherSuite::default());
            for _ in 0..100 {
                let data = random_bytes(rand::random::<usize>() % 1000 + 1);
                
                let hash1 = hash_fn.hash(&data);
                let hash2 = hash_fn.hash(&data);
                if hash1 != hash2 {
                    return Err(anyhow::anyhow!("BLAKE3 not deterministic"));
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
    /// Test BLAKE3 avalanche effect
    async fn test_blake3_avalanche_effect(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "BLAKE3 Avalanche Effect";
        let result = async {
            let hash_fn = Hash::new(CipherSuite::default());
            for _ in 0..50 {
                let mut data = random_bytes(256);
                let original_hash = hash_fn.hash(&data);
                // Flip each bit and verify hash changes significantly
                for byte_idx in 0..data.len() {
                    for bit_idx in 0..8 {
                        data[byte_idx] ^= 1 << bit_idx;
                        let modified_hash = hash_fn.hash(&data);
                        if original_hash == modified_hash {
                            return Err(anyhow::anyhow!(
                                "BLAKE3 no avalanche effect (byte {}, bit {})",
                                byte_idx, bit_idx
                            ));
                        }
                        // Restore bit
                        data[byte_idx] ^= 1 << bit_idx;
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
    /// Test BLAKE3 collision resistance (basic)
    async fn test_blake3_collision_resistance(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "BLAKE3 Collision Resistance";
        let result = async {
            let hash_fn = Hash::new(CipherSuite::default());
            let mut hashes = std::collections::HashSet::new();
            // Generate many hashes and check for collisions
            for _ in 0..10000 {
                let data = random_bytes(rand::random::<usize>() % 1000 + 1);
                let hash = hash_fn.hash(&data);
                if !hashes.insert(hash.clone()) {
                    return Err(anyhow::anyhow!("BLAKE3 collision found"));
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
    /// Test key schedule determinism
    async fn test_key_schedule_determinism(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Key Schedule Determinism";
        let result = async {
            for _ in 0..50 {
                let context = random_bytes(32);
                let secret = random_bytes(32);
                let label = random_bytes(16);
                let ks1 = KeySchedule::new(CipherSuite::default());
                let ks2 = KeySchedule::new(CipherSuite::default());
                let key1 = ks1.derive_key(&context, &secret, &label, 32)?;
                let key2 = ks2.derive_key(&context, &secret, &label, 32)?;
                if key1 != key2 {
                    return Err(anyhow::anyhow!("Key schedule not deterministic"));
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
    /// Test key schedule independence
    async fn test_key_schedule_independence(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Key Schedule Independence";
        let result = async {
            let ks = KeySchedule::new(CipherSuite::default());
            let context = random_bytes(32);
            let secret = random_bytes(32);
            let mut derived_keys = std::collections::HashSet::new();
            // Derive keys with different labels
            for i in 0..100 {
                let label = format!("label_{}", i);
                let key = ks.derive_key(&context, &secret, label.as_bytes(), 32)?;
                
                if !derived_keys.insert(key.clone()) {
                    return Err(anyhow::anyhow!("Key schedule produced duplicate keys"));
                }
                // Ensure key is not all zeros
                if key.iter().all(|&b| b == 0) {
                    return Err(anyhow::anyhow!("Key schedule produced all-zero key"));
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
    /// Test key schedule entropy
    async fn test_key_schedule_entropy(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Key Schedule Entropy";
        let result = async {
            let ks = KeySchedule::new(CipherSuite::default());
            for _ in 0..50 {
                let context = random_bytes(32);
                let secret = random_bytes(32);
                let label = b"test_label";
                let key = ks.derive_key(&context, &secret, label, 32)?;
                // Basic entropy check - no repeated patterns
                let mut pattern_counts = std::collections::HashMap::new();
                for chunk in key.chunks(4) {
                    let pattern = u32::from_le_bytes([
                        chunk.get(0).copied().unwrap_or(0),
                        chunk.get(1).copied().unwrap_or(0),
                        chunk.get(2).copied().unwrap_or(0),
                        chunk.get(3).copied().unwrap_or(0),
                    ]);
                    *pattern_counts.entry(pattern).or_insert(0) += 1;
                }
                // No pattern should appear more than twice in a 32-byte key
                for count in pattern_counts.values() {
                    if *count > 2 {
                        return Err(anyhow::anyhow!("Key schedule low entropy detected"));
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
    /// Test cipher suite compatibility
    async fn test_cipher_suite_compatibility(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Cipher Suite Compatibility";
        let result = async {
            let cipher_suite = CipherSuite::default();
            // Test all components work together
            let keypair = KeyPair::generate(cipher_suite);
            let message = b"test message";
            let signature = keypair.sign(message)?;
            
            if !keypair.verify(message, &signature)? {
                return Err(anyhow::anyhow!("Cipher suite signature integration failed"));
            }
            // Test AEAD integration
            let key = random_bytes(32);
            let nonce = random_bytes(cipher_suite.nonce_size());
            let plaintext = b"test plaintext";
            let aad = b"test aad";
            let cipher = AeadCipher::new(key, cipher_suite)?;
            let ciphertext = cipher.encrypt(&nonce, plaintext, aad)?;
            let decrypted = cipher.decrypt(&nonce, &ciphertext, aad)?;
            if decrypted != plaintext {
                return Err(anyhow::anyhow!("Cipher suite AEAD integration failed"));
            }
            // Test hash integration
            let hash_fn = Hash::new(cipher_suite);
            let hash1 = hash_fn.hash(b"test data");
            let hash2 = hash_fn.hash(b"test data");
            
            if hash1 != hash2 {
                return Err(anyhow::anyhow!("Cipher suite hash integration failed"));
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
    /// Test cipher suite key sizes
    async fn test_cipher_suite_key_sizes(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Cipher Suite Key Sizes";
        let result = async {
            let cipher_suite = CipherSuite::default();
            // Verify expected key sizes
            if cipher_suite.signature_key_size() != 32 {
                return Err(anyhow::anyhow!("Invalid signature key size"));
            }
            if cipher_suite.agreement_key_size() != 32 {
                return Err(anyhow::anyhow!("Invalid agreement key size"));
            }
            if cipher_suite.aead_key_size() != 32 {
                return Err(anyhow::anyhow!("Invalid AEAD key size"));
            }
            if cipher_suite.nonce_size() != 12 {
                return Err(anyhow::anyhow!("Invalid nonce size"));
            }
            if cipher_suite.hash_size() != 32 {
                return Err(anyhow::anyhow!("Invalid hash size"));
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
    /// Run property-based cryptographic tests
    async fn run_property_based_tests(&mut self) -> Result<()> {
        info!("🔍 Running property-based cryptographic tests");
        // Property: Signature verification consistency
        self.test_signature_property().await?;
        
        // Property: Key agreement commutativity
        self.test_key_agreement_property().await?;
        
        // Property: Encryption/decryption roundtrip
        self.test_encryption_property().await?;
        
        // Property: Hash consistency
        self.test_hash_property().await?;
        Ok(())
    }
    /// Property test: Signature verification consistency
    async fn test_signature_property(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Property: Signature Consistency";
        let result = {
            use proptest::test_runner::TestRunner;
            
            let mut runner = TestRunner::default();
            let strategy = any::<Vec<u8>>();
            
            let test_result = runner.run(&strategy, |message| {
                tokio_test::block_on(async {
                    let keypair = KeyPair::generate(CipherSuite::default());
                    let signature = keypair.sign(&message).map_err(|e| proptest::test_runner::TestCaseError::Fail(e.to_string().into()))?;
                    
                    if !keypair.verify(&message, &signature).map_err(|e| proptest::test_runner::TestCaseError::Fail(e.to_string().into()))? {
                        return Err(proptest::test_runner::TestCaseError::Fail("Signature verification failed".into()));
                    }
                    
                    // Verify different message fails
                    if !message.is_empty() {
                        let mut wrong_message = message.clone();
                        wrong_message[0] = wrong_message[0].wrapping_add(1);
                        if keypair.verify(&wrong_message, &signature).map_err(|e| proptest::test_runner::TestCaseError::Fail(e.to_string().into()))? {
                            return Err(proptest::test_runner::TestCaseError::Fail("Wrong message verification should fail".into()));
                        }
                    }
                    
                    Ok(())
                })
            });
            
            test_result.map_err(|e| anyhow::anyhow!("Property test failed: {}", e))
        };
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
    /// Property test: Key agreement commutativity  
    async fn test_key_agreement_property(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Property: Key Agreement Commutativity";
        let result = async {
            for _ in 0..100 {
                let alice = KeyPair::generate(CipherSuite::default());
                let bob = KeyPair::generate(CipherSuite::default());
                let alice_shared = alice.key_agreement(&bob.public_key())?;
                let bob_shared = bob.key_agreement(&alice.public_key())?;
                if alice_shared != bob_shared {
                    return Err(anyhow::anyhow!("Key agreement not commutative"));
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
    /// Property test: Encryption/decryption roundtrip
    async fn test_encryption_property(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Property: Encryption Roundtrip";
        let result = {
            use proptest::test_runner::TestRunner;
            
            let mut runner = TestRunner::default();
            let strategy = (any::<Vec<u8>>(), any::<[u8; 32]>(), any::<[u8; 12]>(), any::<Vec<u8>>());
            
            let test_result = runner.run(&strategy, |(plaintext, key, nonce, aad)| {
                tokio_test::block_on(async {
                    let cipher = AeadCipher::new(key.to_vec(), CipherSuite::default())
                        .map_err(|e| proptest::test_runner::TestCaseError::Fail(e.to_string().into()))?;
                    
                    let ciphertext = cipher.encrypt(&nonce, &plaintext, &aad)
                        .map_err(|e| proptest::test_runner::TestCaseError::Fail(e.to_string().into()))?;
                    
                    let decrypted = cipher.decrypt(&nonce, &ciphertext, &aad)
                        .map_err(|e| proptest::test_runner::TestCaseError::Fail(e.to_string().into()))?;
                    
                    if decrypted != plaintext {
                        return Err(proptest::test_runner::TestCaseError::Fail("Decryption roundtrip failed".into()));
                    }
                    
                    Ok(())
                })
            });
            
            test_result.map_err(|e| anyhow::anyhow!("Property test failed: {}", e))
        };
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
    /// Property test: Hash consistency
    async fn test_hash_property(&mut self) -> Result<()> {
        let start_time = Instant::now();
        let test_name = "Property: Hash Consistency";
        let result = {
            use proptest::test_runner::TestRunner;
            
            let mut runner = TestRunner::default();
            let strategy = any::<Vec<u8>>();
            
            let test_result = runner.run(&strategy, |data| {
                tokio_test::block_on(async {
                    let hash_fn = Hash::new(CipherSuite::default());
                    let hash1 = hash_fn.hash(&data);
                    let hash2 = hash_fn.hash(&data);
                    
                    if hash1 != hash2 {
                        return Err(proptest::test_runner::TestCaseError::Fail("Hash inconsistency".into()));
                    }
                    
                    // Different data should produce different hashes (with high probability)
                    if !data.is_empty() {
                        let mut different_data = data.clone();
                        different_data.push(0);
                        let hash3 = hash_fn.hash(&different_data);
                        if hash1 == hash3 {
                            return Err(proptest::test_runner::TestCaseError::Fail("Hash collision detected".into()));
                        }
                    }
                    
                    Ok(())
                })
            });
            
            test_result.map_err(|e| anyhow::anyhow!("Property test failed: {}", e))
        };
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
// Property testing utilities - using direct TestRunner calls instead of macros
