// @generated automatically by Diesel CLI.

diesel::table! {
    chat_runs (chat_session_id, run_id) {
        chat_session_id -> Text,
        run_id -> Text,
        subscribed_at -> Nullable<BigInt>,
        dismissed -> Bool,
        woken_at -> Nullable<BigInt>,
    }
}

diesel::table! {
    local_experiments (id) {
        id -> Text,
        project_id -> Text,
        parent_experiment_id -> Nullable<Text>,
        slug -> Text,
        branch_name -> Text,
        title -> Nullable<Text>,
        description -> Nullable<Text>,
        run_command -> Text,
        chat_session_id -> Nullable<Text>,
        archived -> Bool,
        run_monitor_json -> Nullable<Jsonb>,
        created_at -> BigInt,
        updated_at -> BigInt,
    }
}

diesel::table! {
    remote_cleanups (run_id) {
        run_id -> Text,
        backend_json -> Jsonb,
        deleted -> Bool,
        attempts -> BigInt,
        next_attempt_at -> BigInt,
        last_error -> Nullable<Text>,
    }
}

diesel::table! {
    machines (id) {
        id -> Text,
        cpus -> Nullable<BigInt>,
        gpus -> Nullable<BigInt>,
        gpus_busy -> Nullable<Text>,
        dedicated_cpus -> Nullable<BigInt>,
        dedicated_gpus -> Nullable<Text>,
        sampled_at -> Nullable<BigInt>,
        on_from -> Nullable<BigInt>,
        on_until -> Nullable<BigInt>,
        held -> Bool,
        suspends -> Nullable<BigInt>,
        updated_at -> BigInt,
        stop_at_end -> Bool,
    }
}

diesel::table! {
    run_collections (run_id, kind) {
        run_id -> Text,
        kind -> Text,
        done -> Bool,
        collected -> Bool,
        refold -> Bool,
        attempts -> BigInt,
        next_attempt_at -> BigInt,
        last_error -> Nullable<Text>,
    }
}

diesel::table! {
    run_monitor_events (run_id, seq) {
        run_id -> Text,
        seq -> BigInt,
        kind -> Text,
        created_at -> BigInt,
        body_json -> Jsonb,
    }
}

diesel::table! {
    run_notices (id) {
        id -> BigInt,
        run_id -> Text,
        chat_session_id -> Text,
        kind -> Text,
        flag_id -> Text,
        dedupe -> Text,
        body -> Text,
        created_at -> BigInt,
        client_turn_id -> Nullable<Text>,
        delivered_at -> Nullable<BigInt>,
        delivery_failures -> BigInt,
        first_failure_at -> Nullable<BigInt>,
        next_delivery_at -> Nullable<BigInt>,
        delivery_error -> Nullable<Text>,
        retired_at -> Nullable<BigInt>,
    }
}

diesel::table! {
    run_queue (id) {
        id -> BigInt,
        project_id -> Text,
        experiment_id -> Text,
        chat_session_id -> Nullable<Text>,
        machine -> Nullable<Text>,
        args_json -> Text,
        needs_cpus -> BigInt,
        needs_gpus -> BigInt,
        gpu_devices -> Nullable<Text>,
        commit_sha -> Nullable<Text>,
        priority -> BigInt,
        rank -> BigInt,
        after_json -> Text,
        state -> Text,
        reason -> Nullable<Text>,
        run_id -> Nullable<Text>,
        resumable -> Bool,
        attempt -> BigInt,
        past_runs -> Text,
        copied_at -> Nullable<BigInt>,
        copy_error -> Nullable<Text>,
        copy_done -> Bool,
        told_lost_at -> Nullable<BigInt>,
        created_at -> BigInt,
        updated_at -> BigInt,
        stopped_for -> Nullable<Text>,
    }
}

diesel::table! {
    runs (id) {
        id -> Text,
        experiment_id -> Text,
        project_id -> Text,
        chat_session_id -> Nullable<Text>,
        status -> Text,
        backend_json -> Jsonb,
        command -> Text,
        commit_sha -> Nullable<Text>,
        result_markdown -> Nullable<Text>,
        cancel_requested -> Bool,
        cancel_reason -> Nullable<Text>,
        cancel_unconfirmed -> Nullable<Jsonb>,
        cancel_accepted_at -> Nullable<BigInt>,
        contact -> Nullable<Jsonb>,
        spec_digest -> Nullable<Text>,
        submission_attempt -> BigInt,
        submission_fence -> Nullable<Jsonb>,
        launch_spec -> Nullable<Jsonb>,
        notify_cursor -> Nullable<Jsonb>,
        waiting_reason -> Nullable<Text>,
        price_json -> Nullable<Jsonb>,
        billed_json -> Nullable<Jsonb>,
        monitor_config_json -> Nullable<Jsonb>,
        monitor_state -> Nullable<Jsonb>,
        stop_context_json -> Nullable<Jsonb>,
        telemetry_report -> Nullable<Jsonb>,
        created_at -> BigInt,
        updated_at -> BigInt,
        started_at -> Nullable<BigInt>,
        ended_at -> Nullable<BigInt>,
        exit_code -> Nullable<BigInt>,
    }
}

diesel::table! {
    home_state (id) {
        id -> BigInt,
        counter -> BigInt,
        name -> Text,
        replaced_by -> Nullable<Text>,
        replaced_counter -> Nullable<BigInt>,
        replaced_at -> Nullable<BigInt>,
        rehome -> Bool,
    }
}

diesel::table! {
    standbys (id) {
        id -> BigInt,
        target -> Text,
        created_at -> BigInt,
        copied_at -> Nullable<BigInt>,
        copy_error -> Nullable<Text>,
        copy_ms -> Nullable<BigInt>,
    }
}

diesel::table! {
    scheduler_events (id) {
        id -> BigInt,
        at -> BigInt,
        entry_id -> Nullable<BigInt>,
        machine -> Nullable<Text>,
        kind -> Text,
        detail -> Text,
    }
}

diesel::table! {
    watch_auth_refusals (harness, profile) {
        harness -> Text,
        profile -> Text,
        revision -> Text,
    }
}

diesel::table! {
    watch_counts (run_id, pattern) {
        run_id -> Text,
        pattern -> Text,
        lines -> BigInt,
        offset -> BigInt,
        ident -> Text,
    }
}

diesel::table! {
    watch_look_runs (look_id, run_id) {
        look_id -> BigInt,
        run_id -> Text,
        key -> Text,
        role -> Text,
        result -> Nullable<Text>,
        template -> Nullable<Text>,
        text -> Nullable<Text>,
        whole -> Nullable<Double>,
        basis_json -> Nullable<Jsonb>,
        cursor_json -> Nullable<Jsonb>,
    }
}

diesel::table! {
    watch_looks (id) {
        id -> BigInt,
        chat_session_id -> Text,
        kind -> Text,
        state -> Text,
        reason -> Text,
        created_at -> BigInt,
        done_at -> Nullable<BigInt>,
        summary_template -> Nullable<Text>,
        summary_text -> Nullable<Text>,
        usage_json -> Nullable<Jsonb>,
        error -> Nullable<Text>,
    }
}

diesel::joinable!(chat_runs -> runs (run_id));
diesel::joinable!(run_collections -> runs (run_id));
diesel::joinable!(run_monitor_events -> runs (run_id));
diesel::joinable!(run_notices -> runs (run_id));
diesel::joinable!(watch_counts -> runs (run_id));
diesel::joinable!(watch_look_runs -> runs (run_id));
diesel::joinable!(watch_look_runs -> watch_looks (look_id));

diesel::allow_tables_to_appear_in_same_query!(
    chat_runs,
    local_experiments,
    machines,
    remote_cleanups,
    run_collections,
    run_monitor_events,
    run_notices,
    run_queue,
    runs,
    scheduler_events,
    watch_auth_refusals,
    watch_counts,
    watch_look_runs,
    watch_looks,
);
