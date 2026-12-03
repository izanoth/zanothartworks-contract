/*!
Non-Fungible Token implementation with JSON serialization.
NOTES:
  - The maximum balance value is limited by U128 (2**128 - 1).
  - JSON calls should pass U128 as a base-10 string. E.g. "100".
  - The contract optimizes the inner trie structure by hashing account IDs. It will prevent some
    abuse of deep tries. Shouldn't be an issue, once NEAR clients implement full hashing of keys.
  - The contract tracks the change in storage before and after the call. If the storage increases,
    the contract requires the caller of the contract to attach enough deposit to the function call
    to cover the storage cost.
    This is done to prevent a denial of service attack on the contract by taking all available storage.
    If the storage decreases, the contract will issue a refund for the cost of the released storage.
    The unused tokens from the attached deposit are also refunded, so it's safe to
    attach more deposit than required.
  - To prevent the deployed contract from being modified or deleted, it should not have any access
    keys on its account.
*/
use near_contract_standards::non_fungible_token::approval::{ 
    NonFungibleTokenApproval,
};
use near_contract_standards::non_fungible_token::core::{
    NonFungibleTokenCore, NonFungibleTokenResolver,
};
use near_contract_standards::non_fungible_token::enumeration::{
    NonFungibleTokenEnumeration,
};
use near_contract_standards::non_fungible_token::metadata::{
    NFTContractMetadata, 
    NonFungibleTokenMetadataProvider, 
    TokenMetadata, 
};
use near_contract_standards::non_fungible_token::NonFungibleToken;
use near_contract_standards::non_fungible_token::{Token, TokenId};
use near_sdk::borsh::{BorshDeserialize, BorshSerialize};
use near_sdk::collections::LazyOption;
use near_sdk::collections::UnorderedMap;
use near_sdk::json_types::U128;
use near_sdk::{
    NearToken,env, near, require, AccountId, BorshStorageKey, PanicOnDefault, Promise, PromiseOrValue,
};
use std::collections::HashMap;
use near_sdk::serde::{Deserialize, Serialize};
use schemars::{
    gen::SchemaGenerator,
    schema::{InstanceType, Schema, SchemaObject},
    JsonSchema,
};

#[derive(Serialize, Deserialize)]
#[serde(crate = "near_sdk::serde")]
pub struct Payout {
    pub payout: HashMap<AccountId, U128>,
}

impl JsonSchema for Payout {
    fn schema_name() -> String {
        "Payout".to_string()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut schema = SchemaObject::default();
        schema.instance_type = Some(InstanceType::Object.into());

        let mut properties = schemars::Map::new();
        properties.insert(
            "payout".to_string(),
            generator.subschema_for::<HashMap<AccountId, String>>(),
        );

        schema.object = Some(Box::new(schemars::schema::ObjectValidation {
            properties,
            ..Default::default()
        }));

        Schema::Object(schema)
    }
}

#[derive(BorshDeserialize, BorshSerialize)]
pub struct NftListing {
    pub seller_id: AccountId,
    pub price_yocto: u128,
}

#[derive(PanicOnDefault)]
#[near(contract_state)]
pub struct Contract {
    tokens: NonFungibleToken,
    metadata: LazyOption<NFTContractMetadata>,
    listings: UnorderedMap<TokenId, NftListing>,
    /// Per-token royalty recipients and their basis-point shares (1 bp = 0.01%).
    royalties: UnorderedMap<TokenId, HashMap<AccountId, u32>>,
}

const DATA_IMAGE_SVG: &str = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxMDI0IiBoZWlnaHQ9IjEwMjQiIHZpZXdCb3g9IjAgMCAxMDI0IDEwMjQiPjxnIHRyYW5zZm9ybT0ibWF0cml4KDEuMTAxMzIgMCAwIDEuMTUzMjcgLTUxLjc3OSAtNzguNDA1KSI+PHBhdGggZD0iTTQ1MS41IDU0Mi4xMTF2MTEuMDQ1aDYyLjg0NnYtMTIuNTk1YTI5IDI5IDAgMCAxLTIuMzQ2LjE1OCAyOC43MiAyOC43MiAwIDAgMS0yOC41MzMtMjYuMzU0WiIgc3R5bGU9Im9wYWNpdHk6MTtmaWxsOiMwMDA7c3Ryb2tlOm5vbmU7c3Ryb2tlLXdpZHRoOjUuMzQxO3N0cm9rZS1saW5lam9pbjpyb3VuZDtzdHJva2UtZGFzaGFycmF5Om5vbmU7c3Ryb2tlLW9wYWNpdHk6MSIvPjxwYXRoIGQ9Ik00NTQuMyA1NDMuMDM3aDExNS40MDF2MjYuNjY5SDQ1NC4zeiIgc3R5bGU9Im9wYWNpdHk6MTtmaWxsOiMwMDA7c3Ryb2tlOiMwMDA7c3Ryb2tlLXdpZHRoOjUuMTE0MztzdHJva2UtbGluZWpvaW46cm91bmQ7c3Ryb2tlLWRhc2hhcnJheTpub25lO3N0cm9rZS1vcGFjaXR5OjEiLz48cGF0aCBkPSJNNDUxLjUgNTQyLjExMXYxMS4wNDVoNjIuODQ2di0xMi41OTVhMjkgMjkgMCAwIDEtMi4zNDYuMTU4IDI4LjcyIDI4LjcyIDAgMCAxLTI4LjUzMy0yNi4zNTRaIiBzdHlsZT0ib3BhY2l0eToxO2ZpbGw6IzAwMDtzdHJva2U6bm9uZTtzdHJva2Utd2lkdGg6NS4zNDE7c3Ryb2tlLWxpbmVqb2luOnJvdW5kO3N0cm9rZS1kYXNoYXJyYXk6bm9uZTtzdHJva2Utb3BhY2l0eToxIiB0cmFuc2Zvcm09InJvdGF0ZSgxODAgNTExLjkxIDUxMS45NCkiLz48cGF0aCBkPSJNNDU0LjMgNTQzLjAzN2gxMTUuNDAxdjI2LjY2OUg0NTQuM3oiIHN0eWxlPSJvcGFjaXR5OjE7ZmlsbDojMDAwO3N0cm9rZTojMDAwO3N0cm9rZS13aWR0aDo1LjExNDM7c3Ryb2tlLWxpbmVqb2luOnJvdW5kO3N0cm9rZS1kYXNoYXJyYXk6bm9uZTtzdHJva2Utb3BhY2l0eToxIiB0cmFuc2Zvcm09InJvdGF0ZSgxODAgNTExLjkxIDUxMS45NCkiLz48Y2lyY2xlIGN4PSI1MTIiIGN5PSI1MTIiIHI9IjE5LjUiIHN0eWxlPSJvcGFjaXR5OjE7ZmlsbDojMDAwO3N0cm9rZTpub25lO3N0cm9rZS13aWR0aDo1LjU1MTA1O3N0cm9rZS1saW5lam9pbjpyb3VuZDtzdHJva2UtZGFzaGFycmF5Om5vbmU7c3Ryb2tlLW9wYWNpdHk6MSIvPjwvZz48L3N2Zz4=";

#[derive(BorshStorageKey)]
#[near]
enum StorageKey {
    NonFungibleToken,
    Metadata,
    TokenMetadata,
    Enumeration,
    Approval,
    Listings,
    Royalties,
}

pub fn transaction_hash(
    signer_account_id: AccountId,
    predecessor_account_id: AccountId,
    block_height: u64,
    block_timestamp: u64,
) -> String {
    let hash = env::sha256(
        format!(
            "{}:{}:{}:{}",
            signer_account_id,
            predecessor_account_id,
            block_height,
            block_timestamp
        )
        .as_bytes(),
    );

    hash.iter()
        .map(|byte| format!("{:02x}", byte))
        .collect()
}

#[near]
impl Contract {
    /// Initializes the contract owned by `owner_id` with
    /// default metadata (for example purposes only).
    #[init]
    pub fn new_default_meta(owner_id: AccountId) -> Self {
        Self::new(
            owner_id,
            NFTContractMetadata {
                spec: "nft-1.0.0".to_string(),
                name: "Zanoth Artworks".to_string(),
                symbol: "ZNT".to_string(),
                icon: Some(DATA_IMAGE_SVG.to_string()),
                base_uri: None,
                reference: None,
		        reference_hash: None,
            },
        )
    }

    #[init]
    pub fn new(owner_id: AccountId, metadata: NFTContractMetadata) -> Self {
        require!(!env::state_exists(), "Already initialized");
        metadata.assert_valid();
        Self {
            tokens: NonFungibleToken::new(
                StorageKey::NonFungibleToken,
                owner_id,
                Some(StorageKey::TokenMetadata),
                Some(StorageKey::Enumeration),
                Some(StorageKey::Approval),
            ),

            metadata: LazyOption::new(
                StorageKey::Metadata,
                Some(&metadata),
            ),

            listings: UnorderedMap::new(StorageKey::Listings),
            royalties: UnorderedMap::new(StorageKey::Royalties),
        }
    }


    #[payable]
    pub fn nft_list(
        &mut self,
        token_id: TokenId,
        price_yocto: U128,
        perpetual_royalties: Option<HashMap<AccountId, u32>>,
    ) {
        assert_eq!(
            env::attached_deposit().as_yoctonear(),
            1,
            "Requires attached deposit of exactly 1 yoctoNEAR"
        );

        require!(price_yocto.0 > 0, "Price must be greater than zero");

        let seller_id = env::predecessor_account_id();

        assert_eq!(
            seller_id,
            self.tokens.owner_id,
            "Unauthorized"
        );

        self
            .tokens
            .nft_token(token_id.clone())
            .expect("Token does not exist");

        let royalties = perpetual_royalties.unwrap_or_default();

        self.validate_royalties(&royalties);

        self.royalties.insert(&token_id, &royalties);

        self.listings.insert(
            &token_id,
            &NftListing {
                seller_id: seller_id.clone(),
                price_yocto: price_yocto.0,
            },
        );

        let tx_hash = transaction_hash(
            seller_id.clone(),
            seller_id.clone(),
            env::block_height(),
            env::block_timestamp(),
        );

        env::log_str(&format!(
            "MARKETPLACE_LIST transaction_hash={} token_id={} seller_id={} price_yocto={}",
            tx_hash,
            token_id,
            seller_id,
            price_yocto.0
        ));
    }

    /// Mint a new token with ID=`token_id` belonging to `token_owner_id`.
    ///
    /// Since this example implements metadata, it also requires per-token metadata to be provided
    /// in this call. `self.tokens.mint` will also require it to be Some, since
    /// `StorageKey::TokenMetadata` was provided at initialization.
    ///
   
    /// following the cross-contract batch actions pattern (Calling Multiple Functions on the Same Contract).
    #[payable]
    pub fn nft_mint_batch_list(
        &mut self,
        token_id: TokenId,
        token_owner_id: AccountId,
        token_metadata: TokenMetadata,
        price_yocto: U128,
        perpetual_royalties: Option<HashMap<AccountId, u32>>,
    ) -> Token {
        assert_eq!(
            env::predecessor_account_id(),
            self.tokens.owner_id,
            "Unauthorized"
        );

        require!(price_yocto.0 > 0, "Price must be greater than zero");

        let royalties = perpetual_royalties.unwrap_or_default();

        self.validate_royalties(&royalties);

        let token = self.tokens.internal_mint(
            token_id.clone(),
            token_owner_id,
            Some(token_metadata),
        );

        self.royalties.insert(&token_id, &royalties);

        self.listings.insert(
            &token_id,
            &NftListing {
                seller_id: token.owner_id.clone(),
                price_yocto: price_yocto.0,
            },
        );

        token
    }

    #[private]
    pub fn nft_mint_batch_list_callback(
        &mut self,
        #[callback_result] call_result: Result<(), near_sdk::PromiseError>,
    ) -> bool {
        if call_result.is_err() {
            env::log_str("nft_mint_batch_list failed");
            false
        } else {
            env::log_str("nft_mint_batch_list was successful!");
            true
        }
    }
  
    /// NEP-199 view method: calculate how a sale balance should be distributed.
    pub fn nft_payout(
        &self,
        token_id: TokenId,
        balance: U128,
        max_len_payout: Option<u32>,
    ) -> Payout {
        self.calculate_payout(&token_id, balance.0, max_len_payout)
    }

    /// NEP-199 transfer method. The caller must be the token owner or an
    /// approved account, as enforced by near-contract-standards. Exactly
    /// 1 yoctoNEAR is required by NEP-171 transfer semantics.
    #[payable]
    pub fn nft_transfer_payout(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
        balance: U128,
        max_len_payout: Option<u32>,
    ) -> Payout {
        assert_eq!(
            env::attached_deposit().as_yoctonear(),
            1,
            "Requires attached deposit of exactly 1 yoctoNEAR"
        );

        let payout = self.calculate_payout(&token_id, balance.0, max_len_payout);
        self.tokens.nft_transfer(receiver_id, token_id, approval_id, memo);
        payout
    }

    fn validate_royalties(
        &self, 
        royalties: &HashMap<AccountId, u32>
    ) -> bool {
        if royalties.len() > 9 {
            return false;
        }

        let total_bps = royalties.values().try_fold(0u32, |total, bps| {
            total.checked_add(*bps)
        }).expect("Royalty basis-point sum overflow");
        require!(total_bps <= 10_000, "Total royalty cannot exceed 10000 basis points");
        require!(
            royalties.len() <= 9,
            "At most 9 royalty beneficiaries are supported"
        );
        true
    }


    /// Shared payout calculation. Royalty values are basis points.
    /// The seller receives the remainder after rounded-down royalty amounts,
    /// which ensures the complete balance is allocated without losing dust.
    fn calculate_payout(
        &self,
        token_id: &TokenId,
        balance: u128,
        max_len_payout: Option<u32>,
    ) -> Payout {
        let token = self.tokens.nft_token(token_id.clone()).expect("Token not found");
        let seller_id = token.owner_id;
        let royalties = self.royalties.get(token_id).unwrap_or_default();
        
        self.validate_royalties(&royalties);

        let mut payout: HashMap<AccountId, U128> = HashMap::new();
        let mut total_royalty_amount: u128 = 0;

        for (account_id, bps) in royalties.iter() {
            let amount = balance / 10_000 * (*bps as u128)
                + (balance % 10_000) * (*bps as u128) / 10_000;
            total_royalty_amount = total_royalty_amount
                .checked_add(amount)
                .expect("Payout sum overflow");
            let existing = payout.get(account_id).map(|value| value.0).unwrap_or(0);
            payout.insert(
                account_id.clone(),
                U128(existing.checked_add(amount).expect("Payout amount overflow")),
            );
        }

        require!(
            total_royalty_amount <= balance,
            "Royalty payout exceeds sale balance"
        );
        let seller_remainder = balance - total_royalty_amount;
        let existing_seller_amount = payout.get(&seller_id).map(|value| value.0).unwrap_or(0);
        payout.insert(
            seller_id,
            U128(existing_seller_amount.checked_add(seller_remainder)
                .expect("Seller payout amount overflow")),
        );

        if let Some(max_len) = max_len_payout {
            require!(
                payout.len() <= max_len as usize,
                "Payout exceeds max_len_payout"
            );
        }

        Payout { payout }
    }

    #[payable]
    pub fn nft_buy(
        &mut self,
        token_id: TokenId,
        memo: Option<String>,
    ) -> Promise {
        let buyer_id = env::predecessor_account_id();

        let attached_deposit =
            env::attached_deposit().as_yoctonear();

        let listing = self
            .listings
            .get(&token_id)
            .expect("NFT is not listed for sale");

        assert_eq!(
            attached_deposit,
            listing.price_yocto,
            "Attached deposit does not match NFT price"
        );

        assert_ne!(
            buyer_id,
            listing.seller_id,
            "Seller cannot buy their own NFT"
        );

        let token = self
            .tokens
            .nft_token(token_id.clone())
            .expect("Token not found");

        assert_eq!(
            token.owner_id,
            listing.seller_id,
            "NFT owner changed after listing"
        );

        let seller_id = listing.seller_id.clone();

        /*
        * Capture the transaction hash before emitting the event.
        */
        let signer = env::signer_account_id();
        let predecessor = env::predecessor_account_id();
        let block_height = env::block_height();
        let block_timestamp = env::block_timestamp();
        let transaction_hash = transaction_hash(signer, predecessor, block_height, block_timestamp);

        // Compute and validate payout before mutating ownership/listing.
        // A combined NFT+marketplace contract can use the internal transfer
        // after validating the listing; no external approval is needed for
        // this contract's own marketplace path.
        let payout = self.calculate_payout(&token_id, attached_deposit, Some(10));

        self.tokens.internal_transfer(
            &seller_id,
            &buyer_id,
            &token_id,
            None,
            memo.clone(),
        );
        self.listings.remove(&token_id);

        // Distribute the sale balance to the payout recipients. NEAR promises
        // are asynchronous; successful scheduling does not guarantee that all
        // recipients ultimately receive funds (see notes in the report).
        let mut payment: Option<Promise> = None;
        for (account_id, amount) in payout.payout {
            env::log_str(&format!(
                "PAYOUT recipient={} amount={}",
                account_id, amount.0
            ));
            let transfer = Promise::new(account_id)
                .transfer(NearToken::from_yoctonear(amount.0));
            payment = Some(match payment {
                Some(previous) => previous.then(transfer),
                None => transfer,
            });
        }
        let payment = payment.expect("Payout is empty");

        /*
        * Emit a machine-readable correlation record.
        */
        let memo_value = memo.unwrap_or_default();

        env::log_str(&format!(
            "MARKETPLACE_BUY transaction_hash={} token_id={} seller_id={} buyer_id={} price_yocto={} memo={}",
            transaction_hash,
            token_id,
            seller_id,
            buyer_id,
            attached_deposit,
            memo_value
        ));

        payment
    }
}

#[near]
impl NonFungibleTokenCore for Contract {
    #[payable]
    fn nft_transfer(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
    ) {
        self.tokens
            .nft_transfer(receiver_id, token_id, approval_id, memo);
    }

    #[payable]
    fn nft_transfer_call(
        &mut self,
        receiver_id: AccountId,
        token_id: TokenId,
        approval_id: Option<u64>,
        memo: Option<String>,
        msg: String,
    ) -> PromiseOrValue<bool> {
        self.tokens
            .nft_transfer_call(receiver_id, token_id, approval_id, memo, msg)
    }

    fn nft_token(&self, token_id: TokenId) -> Option<Token> {
        self.tokens.nft_token(token_id)
    }
}

/*Your methods are already #[payable].
 The 1 yoctoNEAR is attached by the caller; 
 it is not added to self.tokens.nft_transfer(...). 
 For a Rust cross-contract call to your contract, 
 attach it on the call builder:

nft_contract::ext(contract_id) 
    .with_attached_deposit(NearToken::from_yoctonear(1)) 
        .nft_transfer(receiver_id, token_id, approval_id, memo);
        
The NFT standard requires exactly 1 yoctoNEAR for nft_transfer*/

#[near]
impl NonFungibleTokenResolver for Contract {
    #[private]
    fn nft_resolve_transfer(
        &mut self,
        previous_owner_id: AccountId,
        receiver_id: AccountId,
        token_id: TokenId,
        approved_account_ids: Option<HashMap<AccountId, u64>>,
    ) -> bool {
        self.tokens.nft_resolve_transfer(
            previous_owner_id,
            receiver_id,
            token_id,
            approved_account_ids,
        )
    }
}

#[near]
impl NonFungibleTokenApproval for Contract {
    #[payable]
    fn nft_approve(
        &mut self,
        token_id: TokenId,
        account_id: AccountId,
        msg: Option<String>,
    ) -> Option<Promise> {
        self.tokens.nft_approve(token_id, account_id, msg)
    }

    #[payable]
    fn nft_revoke(&mut self, token_id: TokenId, account_id: AccountId) {
        self.tokens.nft_revoke(token_id, account_id);
    }

    #[payable]
    fn nft_revoke_all(&mut self, token_id: TokenId) {
        self.tokens.nft_revoke_all(token_id);
    }

    fn nft_is_approved(
        &self,
        token_id: TokenId,
        approved_account_id: AccountId,
        approval_id: Option<u64>,
    ) -> bool {
        self.tokens
            .nft_is_approved(token_id, approved_account_id, approval_id)
    }
}

#[near]
impl NonFungibleTokenEnumeration for Contract {
    fn nft_total_supply(&self) -> U128 {
        self.tokens.nft_total_supply()
    }

    fn nft_tokens(&self, from_index: Option<U128>, limit: Option<u64>) -> Vec<Token> {
        self.tokens.nft_tokens(from_index, limit)
    }

    fn nft_supply_for_owner(&self, account_id: AccountId) -> U128 {
        self.tokens.nft_supply_for_owner(account_id)
    }

    fn nft_tokens_for_owner(
        &self,
        account_id: AccountId,
        from_index: Option<U128>,
        limit: Option<u64>,
    ) -> Vec<Token> {
        self.tokens
            .nft_tokens_for_owner(account_id, from_index, limit)
    }
}

#[near]
impl NonFungibleTokenMetadataProvider for Contract {
    fn nft_metadata(&self) -> NFTContractMetadata {
        self.metadata.get().unwrap()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use near_sdk::test_utils::{accounts, VMContextBuilder};
    use near_sdk::{testing_env, NearToken};
    use std::collections::HashMap;

    use super::*;

    const ZERO_NEAR: NearToken = NearToken::from_yoctonear(0);
    const ONE_YOCTONEAR: NearToken = NearToken::from_yoctonear(1);
    const MINT_STORAGE_COST: NearToken = NearToken::from_yoctonear(5870000000000000000000);
    const APPROVE_STORAGE_COST: NearToken = NearToken::from_yoctonear(150000000000000000000);

    fn get_context(predecessor_account_id: AccountId) -> VMContextBuilder {
        let mut builder = VMContextBuilder::new();
        builder
            .current_account_id(accounts(0))
            .signer_account_id(predecessor_account_id.clone())
            .predecessor_account_id(predecessor_account_id);
        builder
    }

    fn sample_token_metadata() -> TokenMetadata {
        TokenMetadata {
            title: Some("Olympus Mons".into()),
            description: Some("The tallest mountain in the charted solar system".into()),
            media: None,
            media_hash: None,
            copies: Some(1u64),
            issued_at: None,
            expires_at: None,
            starts_at: None,
            updated_at: None,
            extra: None,
            reference: None,
            reference_hash: None,
        }
    }

    #[test]
    fn test_new() {
        let mut context = get_context(accounts(1));
        testing_env!(context.build());
        let contract = Contract::new_default_meta(accounts(1).into());
        testing_env!(context.is_view(true).build());
        assert_eq!(contract.nft_token("1".to_string()), None);
    }

    #[test]
    #[should_panic(expected = "The contract is not initialized")]
    fn test_default() {
        let context = get_context(accounts(1));
        testing_env!(context.build());
        let _contract = Contract::default();
    }

    #[test]
    fn test_mint() {
        let mut context = get_context(accounts(0));
        testing_env!(context.build());
        let mut contract = Contract::new_default_meta(accounts(0).into());

        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(MINT_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());

        let token_id = "0".to_string();
        let token = contract.nft_mint(token_id.clone(), accounts(0), sample_token_metadata(), None);
        assert_eq!(token.token_id, token_id);
        assert_eq!(token.owner_id, accounts(0));
        assert_eq!(token.metadata.unwrap(), sample_token_metadata());
        assert_eq!(token.approved_account_ids.unwrap(), HashMap::new());
    }

    #[test]
    fn test_transfer() {
        let mut context = get_context(accounts(0));
        testing_env!(context.build());
        let mut contract = Contract::new_default_meta(accounts(0).into());

        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(MINT_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());
        let token_id = "0".to_string();
        contract.nft_mint(token_id.clone(), accounts(0), sample_token_metadata(), None);

        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(ONE_YOCTONEAR)
            .predecessor_account_id(accounts(0))
            .build());
        contract.nft_transfer(accounts(1), token_id.clone(), None, None);

        testing_env!(context
            .storage_usage(env::storage_usage())
            .account_balance(env::account_balance())
            .is_view(true)
            .attached_deposit(ZERO_NEAR)
            .build());
        if let Some(token) = contract.nft_token(token_id.clone()) {
            assert_eq!(token.token_id, token_id);
            assert_eq!(token.owner_id, accounts(1));
            assert_eq!(token.metadata.unwrap(), sample_token_metadata());
            assert_eq!(token.approved_account_ids.unwrap(), HashMap::new());
        } else {
            panic!("token not correctly created, or not found by nft_token");
        }
    }

    #[test]
    fn test_approve() {
        let mut context = get_context(accounts(0));
        testing_env!(context.build());
        let mut contract = Contract::new_default_meta(accounts(0).into());

        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(MINT_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());
        let token_id = "0".to_string();
        contract.nft_mint(token_id.clone(), accounts(0), sample_token_metadata(), None);

        // alice approves bob
        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(APPROVE_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());
        contract.nft_approve(token_id.clone(), accounts(1), None);

        testing_env!(context
            .storage_usage(env::storage_usage())
            .account_balance(env::account_balance())
            .is_view(true)
            .attached_deposit(ZERO_NEAR)
            .build());
        assert!(contract.nft_is_approved(token_id.clone(), accounts(1), Some(1)));
    }

    #[test]
    fn test_revoke() {
        let mut context = get_context(accounts(0));
        testing_env!(context.build());
        let mut contract = Contract::new_default_meta(accounts(0).into());

        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(MINT_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());
        let token_id = "0".to_string();
        contract.nft_mint(token_id.clone(), accounts(0), sample_token_metadata(), None);

        // alice approves bob
        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(APPROVE_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());
        contract.nft_approve(token_id.clone(), accounts(1), None);

        // alice revokes bob
        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(ONE_YOCTONEAR)
            .predecessor_account_id(accounts(0))
            .build());
        contract.nft_revoke(token_id.clone(), accounts(1));
        testing_env!(context
            .storage_usage(env::storage_usage())
            .account_balance(env::account_balance())
            .is_view(true)
            .attached_deposit(ZERO_NEAR)
            .build());
        assert!(!contract.nft_is_approved(token_id.clone(), accounts(1), None));
    }

    #[test]
    fn test_revoke_all() {
        let mut context = get_context(accounts(0));
        testing_env!(context.build());
        let mut contract = Contract::new_default_meta(accounts(0).into());

        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(MINT_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());
        let token_id = "0".to_string();
        contract.nft_mint(token_id.clone(), accounts(0), sample_token_metadata(), None);

        // alice approves bob
        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(APPROVE_STORAGE_COST)
            .predecessor_account_id(accounts(0))
            .build());
        contract.nft_approve(token_id.clone(), accounts(1), None);

        // alice revokes bob
        testing_env!(context
            .storage_usage(env::storage_usage())
            .attached_deposit(ONE_YOCTONEAR)
            .predecessor_account_id(accounts(0))
            .build());
        contract.nft_revoke_all(token_id.clone());
        testing_env!(context
            .storage_usage(env::storage_usage())
            .account_balance(env::account_balance())
            .is_view(true)
            .attached_deposit(ZERO_NEAR)
            .build());
        assert!(!contract.nft_is_approved(token_id.clone(), accounts(1), Some(1)));
    }
}
