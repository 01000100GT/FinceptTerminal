UPDATE llm_global_settings SET max_tokens = 0 WHERE max_tokens = 2000;
UPDATE llm_profiles SET max_tokens = 0 WHERE max_tokens = 2000;
