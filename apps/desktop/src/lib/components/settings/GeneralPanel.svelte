<script lang="ts">
  import type { GeneralSettingsData } from "$lib/types";
  let {
    value = $bindable(),
    saving = false,
  }: { value: GeneralSettingsData; saving?: boolean } = $props();
</script>

<section class="settings-form mx-auto w-full max-w-3xl" aria-label="常规设置">
  <div class="settings-section-heading">
    <div>
      <h2>对话执行</h2>
      <p>步数与输出上限可在空闲时保存并应用。</p>
    </div>
  </div>
  <div class="settings-fields">
    <div class="settings-two-columns">
      <label>
        每轮最大步数<input
          type="number"
          min="1"
          max="1000"
          bind:value={value.max_steps}
          disabled={saving}
        />
      </label><label>
        单次输出 token 上限<input
          type="number"
          min="1"
          value={value.max_output_tokens ?? ""}
          oninput={(event) =>
            (value.max_output_tokens = event.currentTarget.value
              ? Number(event.currentTarget.value)
              : null)}
          placeholder="留空使用服务端默认"
          disabled={saving}
        />
      </label>
    </div>
    <div class="settings-section-heading mt-5">
      <div>
        <h2>查询与连接池</h2>
        <p>以下参数保存后重启生效。</p>
      </div>
    </div>
    <div class="settings-two-columns">
      <label>
        查询最多返回行数<input
          type="number"
          min="1"
          max="10000"
          bind:value={value.max_rows}
          disabled={saving}
        />
      </label>
      <label>
        查询结果上限（字节）<input
          type="number"
          min="256"
          max="16777216"
          bind:value={value.max_result_bytes}
          disabled={saving}
        />
      </label>
      <label>
        查询执行预算（毫秒）<input
          type="number"
          min="1"
          max="300000"
          bind:value={value.budget_ms}
          disabled={saving}
        />
      </label>
      <label>
        只读池最大连接数<input
          type="number"
          min="1"
          max="64"
          bind:value={value.query_connections}
          disabled={saving}
        />
      </label>
      <label>
        业务池最大连接数<input
          type="number"
          min="1"
          max="64"
          bind:value={value.write_connections}
          disabled={saving}
        />
      </label>
      <label>
        获取连接超时（毫秒）<input
          type="number"
          min="1"
          max="300000"
          bind:value={value.acquire_timeout_ms}
          disabled={saving}
        />
      </label>
      <label>
        SQLite 锁等待（毫秒）<input
          type="number"
          min="0"
          max="300000"
          bind:value={value.busy_timeout_ms}
          disabled={saving}
        />
      </label>
    </div>
    <label>
      日志过滤<input
        bind:value={value.log_filter}
        placeholder="info 或 agent=debug,store=info"
        disabled={saving}
      /><span class="settings-hint">日志配置重启后生效。</span>
    </label>
  </div>
</section>
