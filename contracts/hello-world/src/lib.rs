#![allow(non_snake_case)]
#![no_std]

use soroban_sdk::{contract, contracttype, contractimpl, log, Env, Symbol, String, symbol_short, Address};

// Structure to track overall parking statistics
#[contracttype]
#[derive(Clone)]
pub struct ParkingStats {
    pub total_spaces: u64,      // Total parking spaces available
    pub occupied_spaces: u64,   // Currently occupied spaces
    pub available_spaces: u64,  // Currently available spaces
    pub total_revenue: u64,     // Total tokens collected
}

// Structure for individual parking space
#[contracttype]
#[derive(Clone)]
pub struct ParkingSpace {
    pub space_id: u64,          // Unique space identifier
    pub is_occupied: bool,      // Occupancy status
    pub user_address: Address,  // Address of current user (if occupied)
    pub start_time: u64,        // Parking start timestamp
    pub hourly_rate: u64,       // Cost per hour in tokens
}

// Storage keys
const PARKING_STATS: Symbol = symbol_short!("P_STATS");
const SPACE_COUNT: Symbol = symbol_short!("S_COUNT");

// Enum for mapping space IDs to parking spaces
#[contracttype]
pub enum SpaceBook {
    Space(u64)
}

#[contract]
pub struct ParkSmartContract;

#[contractimpl]
impl ParkSmartContract {
    
    // Initialize the parking system with total spaces and hourly rate
    pub fn initialize_parking(env: Env, total_spaces: u64, hourly_rate: u64) {
        let parking_stats = ParkingStats {
            total_spaces,
            occupied_spaces: 0,
            available_spaces: total_spaces,
            total_revenue: 0,
        };
        
        // Initialize all parking spaces
        for space_id in 1..=total_spaces {
            let parking_space = ParkingSpace {
                space_id,
                is_occupied: false,
                user_address: env.current_contract_address(), // Default address
                start_time: 0,
                hourly_rate,
            };
            env.storage().instance().set(&SpaceBook::Space(space_id), &parking_space);
        }
        
        env.storage().instance().set(&PARKING_STATS, &parking_stats);
        env.storage().instance().set(&SPACE_COUNT, &total_spaces);
        env.storage().instance().extend_ttl(5000, 5000);
        
        log!(&env, "ParkSmart initialized with {} spaces at {} tokens/hour", total_spaces, hourly_rate);
    }
    
    // Reserve and occupy a parking space
    pub fn park_vehicle(env: Env, user: Address, payment_tokens: u64) -> u64 {
        user.require_auth();
        
        let mut stats = Self::get_parking_stats(env.clone());
        
        // Check if spaces are available
        if stats.available_spaces == 0 {
            log!(&env, "No parking spaces available");
            panic!("No parking spaces available");
        }
        
        // Find first available space
        let total_spaces = env.storage().instance().get(&SPACE_COUNT).unwrap_or(0);
        let mut allocated_space_id = 0;
        
        for space_id in 1..=total_spaces {
            let mut space = Self::get_parking_space(env.clone(), space_id);
            if !space.is_occupied {
                // Allocate this space
                let current_time = env.ledger().timestamp();
                
                space.is_occupied = true;
                space.user_address = user.clone();
                space.start_time = current_time;
                
                // Check if payment is sufficient for at least 1 hour
                if payment_tokens < space.hourly_rate {
                    log!(&env, "Insufficient tokens. Required: {}, Provided: {}", space.hourly_rate, payment_tokens);
                    panic!("Insufficient payment tokens");
                }
                
                // Update space
                env.storage().instance().set(&SpaceBook::Space(space_id), &space);
                allocated_space_id = space_id;
                break;
            }
        }
        
        if allocated_space_id == 0 {
            panic!("Failed to allocate parking space");
        }
        
        // Update parking statistics
        stats.occupied_spaces += 1;
        stats.available_spaces -= 1;
        stats.total_revenue += payment_tokens;
        
        env.storage().instance().set(&PARKING_STATS, &stats);
        env.storage().instance().extend_ttl(5000, 5000);
        
        log!(&env, "Vehicle parked in space {} by user", allocated_space_id);
        allocated_space_id
    }
    
    // Release a parking space and calculate final payment
    pub fn release_space(env: Env, user: Address, space_id: u64) -> u64 {
        user.require_auth();
        
        let mut space = Self::get_parking_space(env.clone(), space_id);
        let mut stats = Self::get_parking_stats(env.clone());
        
        // Verify user owns this space
        if !space.is_occupied || space.user_address != user {
            log!(&env, "Space {} is not occupied by this user", space_id);
            panic!("Space not occupied by user or invalid space");
        }
        
        let current_time = env.ledger().timestamp();
        let parking_duration = current_time - space.start_time;
        
        // Calculate hours (minimum 1 hour charge)
        let hours_parked = if parking_duration <= 3600 { 1 } else { (parking_duration + 3599) / 3600 };
        let total_cost = hours_parked * space.hourly_rate;
        
        // Release the space
        space.is_occupied = false;
        space.user_address = env.current_contract_address(); // Reset to default
        space.start_time = 0;
        
        // Update statistics
        stats.occupied_spaces -= 1;
        stats.available_spaces += 1;
        
        env.storage().instance().set(&SpaceBook::Space(space_id), &space);
        env.storage().instance().set(&PARKING_STATS, &stats);
        env.storage().instance().extend_ttl(5000, 5000);
        
        log!(&env, "Space {} released. Total cost: {} tokens for {} hours", space_id, total_cost, hours_parked);
        total_cost
    }
    
    // View overall parking statistics
    pub fn get_parking_stats(env: Env) -> ParkingStats {
        env.storage().instance().get(&PARKING_STATS).unwrap_or(ParkingStats {
            total_spaces: 0,
            occupied_spaces: 0,
            available_spaces: 0,
            total_revenue: 0,
        })
    }
    
    // View specific parking space details
    pub fn get_parking_space(env: Env, space_id: u64) -> ParkingSpace {
        let key = SpaceBook::Space(space_id);
        env.storage().instance().get(&key).unwrap_or(ParkingSpace {
            space_id: 0,
            is_occupied: false,
            user_address: env.current_contract_address(),
            start_time: 0,
            hourly_rate: 0,
        })
    }
}