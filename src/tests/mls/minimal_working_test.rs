// Copyright 2024 Saorsa Labs Limited
//
// Minimal working MLS test to verify compilation and execution

use saorsa_mls::*;
use anyhow::Result;

#[tokio::test]
async fn test_basic_mls_functionality() -> Result<()> {
    println!("🧪 Testing basic MLS functionality...");
    
    // Test 1: Group creation
    let config = GroupConfig::default();
    let creator = MemberIdentity::generate();
    let creator_id = creator.id;
    
    let mut group = MlsGroup::new(config, creator).await?;
    assert_eq!(group.current_epoch(), 0);
    assert_eq!(group.member_count(), 1);
    assert!(group.is_member_active(&creator_id));
    println!("✅ Group creation successful");
    
    // Test 2: Member addition
    let new_member = MemberIdentity::generate();
    let new_member_id = new_member.id;
    let _welcome = group.add_member(&new_member).await?;
    assert_eq!(group.member_count(), 2);
    assert!(group.is_member_active(&new_member_id));
    println!("✅ Member addition successful");
    
    // Test 3: Message encryption/decryption
    let plaintext = b"Hello, MLS!";
    let encrypted = group.encrypt_message(plaintext).await?;
    let decrypted = group.decrypt_message(&encrypted).await?;
    assert_eq!(plaintext.to_vec(), decrypted);
    println!("✅ Message encryption/decryption successful");
    
    // Test 4: Member removal
    group.remove_member(&new_member_id).await?;
    assert_eq!(group.member_count(), 1);
    assert!(!group.is_member_active(&new_member_id));
    println!("✅ Member removal successful");
    
    // Test 5: Epoch update
    let initial_epoch = group.current_epoch();
    group.update_epoch().await?;
    assert!(group.current_epoch() > initial_epoch);
    println!("✅ Epoch update successful");
    
    println!("🎉 All basic MLS tests passed!");
    Ok(())
}

#[tokio::test]
async fn test_large_group() -> Result<()> {
    println!("🧪 Testing large group operations...");
    
    let config = GroupConfig::default();
    let creator = MemberIdentity::generate();
    let mut group = MlsGroup::new(config, creator).await?;
    
    // Add 50 members
    for i in 0..50 {
        let member = MemberIdentity::generate();
        group.add_member(&member).await?;
        if (i + 1) % 10 == 0 {
            println!("  Added {} members...", i + 1);
        }
    }
    
    assert_eq!(group.member_count(), 51); // creator + 50 members
    println!("✅ Large group creation successful");
    
    // Test messaging in large group
    let message = b"Message to large group";
    let encrypted = group.encrypt_message(message).await?;
    let decrypted = group.decrypt_message(&encrypted).await?;
    assert_eq!(message.to_vec(), decrypted);
    println!("✅ Large group messaging successful");
    
    println!("🎉 Large group tests passed!");
    Ok(())
}

#[tokio::test]
async fn test_concurrent_messages() -> Result<()> {
    use futures::future::join_all;
    
    println!("🧪 Testing concurrent message operations...");
    
    let config = GroupConfig::default();
    let creator = MemberIdentity::generate();
    let group = MlsGroup::new(config, creator).await?;
    
    // Send multiple messages concurrently
    let messages = vec![
        b"Message 1".to_vec(),
        b"Message 2".to_vec(),
        b"Message 3".to_vec(),
        b"Message 4".to_vec(),
        b"Message 5".to_vec(),
    ];
    
    let encrypt_futures = messages.iter().map(|msg| {
        let g = &group;
        async move {
            g.encrypt_message(msg).await
        }
    });
    
    let encrypted_messages = join_all(encrypt_futures).await;
    
    // Verify all encryptions succeeded
    for (i, result) in encrypted_messages.iter().enumerate() {
        assert!(result.is_ok(), "Encryption {} failed", i);
    }
    
    // Decrypt all messages
    let decrypt_futures = encrypted_messages.into_iter().map(|enc_result| {
        let g = &group;
        async move {
            if let Ok(encrypted) = enc_result {
                g.decrypt_message(&encrypted).await
            } else {
                Err(MlsError::DecryptionFailed)
            }
        }
    });
    
    let decrypted_messages = join_all(decrypt_futures).await;
    
    // Verify all decryptions succeeded and match original
    for (i, (original, decrypted_result)) in messages.iter().zip(decrypted_messages.iter()).enumerate() {
        assert!(decrypted_result.is_ok(), "Decryption {} failed", i);
        assert_eq!(original, &decrypted_result.as_ref().unwrap(), "Message {} mismatch", i);
    }
    
    println!("✅ Concurrent message operations successful");
    println!("🎉 Concurrent tests passed!");
    Ok(())
}