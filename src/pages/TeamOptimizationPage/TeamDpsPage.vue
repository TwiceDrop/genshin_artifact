<template>
 <div class="team-dps">
  <section class="dps-card general-card">
   <header class="card-heading"><h3><i-ep-setting/>通用设置</h3><UiButton ref="enemySettingsTrigger" :disabled="busy" @click="showEnemy=true">敌人设置</UiButton></header>
   <div class="general-grid">
    <div class="setting-field"><label>角色等级 <span class="role-chip">{{ labels[editingRole] }}</span></label><select-character-level use-ui-select :model-value="characterLevelLabel(editingMember.character.level,editingMember.character.ascend)" :disabled="busy" @update:model-value="setLevel(editingMember.character,$event)"/></div>
    <div class="setting-field"><label>敌人等级</label><TeamNumberInput v-model="enemyConfig.level" :min="60" :max="120" :disabled="busy" aria-label="敌人等级"/><TeamSlider v-model="enemyConfig.level" :min="60" :max="120" :disabled="busy" label="敌人等级"/></div>
    <div class="setting-field"><label>初始生命值 % <span class="role-chip">{{ labels[editingRole] }}</span></label><TeamNumberInput v-model="initialHp[editingRole]" :min="0" :max="100" :precision="2" :disabled="busy" aria-label="初始生命值 %"/><TeamSlider v-model="initialHp[editingRole]" :min="0" :max="100" :step="0.01" :disabled="busy" label="初始生命值 %"/></div>
   </div>
  </section>
  <div class="team-workspace">
   <div class="team-editor">
    <section class="dps-card team-card">
     <header class="card-heading"><h3><i-ep-user-filled/>队伍配置</h3><span class="axis-duration">{{ number(axisDurationMs/1000) }}s</span></header>
     <div class="team-roster">
      <button v-for="(role,r) in roles" :key="role" class="roster-member" :class="{active:editingRole===r}" :style="{'--role-accent':elementColors[characterData[role].element]}" :aria-pressed="editingRole===r" @click="editingRole=r"><img :src="characterData[role].avatar" alt=""/><strong>{{ labels[r] }}</strong><span>C{{ members[r].character.constellation }} · R{{ members[r].weapon.refine }}</span></button>
     </div>
    </section>
    <section class="dps-card member">
     <header class="card-heading"><h3><i-ep-edit/>{{ labels[editingRole] }} · 装备配置</h3><UiButton ref="memberSettingsTrigger" :disabled="busy" @click="openMemberSettings(editingRole)">配装设置</UiButton></header>
     <fieldset class="team-fieldset member-form" :disabled="busy">
      <div class="team-form-item"><span class="team-field-label">角色预设</span><TeamSearchChoice :model-value="names[editingRole]" @update:model-value="selectMemberPreset(editingRole,$event as string)" label="角色预设" placeholder="选择角色预设" :disabled="busy"
       :options="rolePresets(roles[editingRole]).map(p=>({value:p.name,label:presetStore.displayName(p.name)}))"/></div>
      <div class="member-character-cards">
       <CharacterConstellation :entry="editingCharacterEntry" :context-key="editingRole" direct-selection :disabled="busy"
        @change-rank="changeTeamConstellation(editingMember.character, $event)"/>
       <CharacterTalentCards :entry="editingCharacterEntry" :context-key="editingRole" effective-levels :disabled="busy" @change-levels="changeTalentLevels"/>
      </div>
      <div class="member-weapon">
       <div class="member-weapon-fields">
        <div class="team-form-item"><span class="team-field-label">武器等级</span><SelectWeaponLevel use-ui-select :model-value="characterLevelLabel(editingMember.weapon.level,editingMember.weapon.ascend)" :disabled="busy" @update:model-value="setLevel(editingMember.weapon,$event)"/></div>
        <div class="team-form-item"><span class="team-field-label">精炼</span><UiSelect :model-value="String(editingMember.weapon.refine)" label="精炼" :options="refineOptions" :disabled="busy"
         @update:model-value="editingMember.weapon.refine=Number($event)"/></div>
       </div>
       <WeaponDisplay :weapon="editingMember.weapon">
        <template #image="{ src }">
         <UiButton ref="weaponPickerTrigger" class="member-weapon-trigger" :disabled="busy" aria-label="选择武器" aria-haspopup="dialog" @click="weaponPickerOpen=true">
          <img :src="src" alt=""/>
         </UiButton>
        </template>
       </WeaponDisplay>
      </div>
      <item-config shadcn v-if="weaponConfigs(editingRole).length" v-model="editingMember.weapon.params" :item-name="editingMember.weapon.name" :configs="weaponConfigs(editingRole)"/>
      <div v-for="f in manualWeaponConfigs(editingRole)" :key="f.key" class="team-form-item"><span class="team-field-label">{{ f.label }}</span><TeamNumberInput
       :model-value="weaponConditions[editingRole][editingMember.weapon.name][f.key]*f.scale" :min="f.min" :max="f.max" :precision="2" :aria-label="f.label"
       @update:model-value="weaponConditions[editingRole][editingMember.weapon.name][f.key]=$event/f.scale"/></div>
      <div v-if="editingMember.weapon.name==='TheWidsith'" class="team-form-item"><span class="team-field-label">流浪乐章曲目</span><UiSelect v-model="widsithMode[editingRole]" label="流浪乐章曲目" :disabled="busy" :options="WIDSITH_THEMES.map(([value,label])=>({value,label}))"/></div>
     </fieldset>
     <CharacterWeaponPicker :key="editingRole" v-model="weaponPickerOpen" pick-only :character-label="labels[editingRole]"
      :weapon-key="editingMember.weapon.name" :weapon="editingMember.weapon" :available-weapons="availableWeapons(roles[editingRole])"
      :signatures="characterSignatureWeapons(roles[editingRole])" :return-focus="() => weaponPickerTrigger?.$el.focus({preventScroll:true})"
      @choose="changeWeapon(editingRole,$event)"/>
    </section>
   </div>
   <aside class="dps-card character-panel">
    <header class="card-heading"><h3><i-ep-tickets/>所选搭配面板</h3></header>
    <div class="panel-identity"><img :src="characterData[roles[editingRole]].avatar" alt=""/><div><h3>{{ labels[editingRole] }}</h3><div v-if="panelProfile" class="panel-badges"><span>Lv.{{ panelProfile.character.level }}</span><span>C{{ panelProfile.character.constellation }}</span><span>R{{ panelProfile.weapon.refine }}</span></div></div></div>
    <template v-if="displayPanels"><dl class="panel-stats"><div v-for="[key,title,factor] in panelFields" :key="key"><dt>{{ title }}</dt><dd>{{ number(panelSum(displayPanels[editingRole][key])*factor) }}{{ factor===100?'%':'' }}</dd></div></dl><div class="panel-weapon"><img :src="weaponData[panelProfile.weapon.name].url" alt=""/><span>{{ locale[weaponData[panelProfile.weapon.name].nameLocale] }}</span></div></template>
    <div v-else class="panel-empty">暂无计算结果</div>
   </aside>
  </div>
  <section class="dps-card optimization-card">
  <header class="card-heading"><h3><i-ep-operation/>联合优化</h3></header>
  <div class="controls optimization-fields">
   <label>优化目标 <UiSelect v-model="objective" label="优化目标" :disabled="busy" :options="[{value:'damage',label:'总伤最高'},{value:'dps',label:'总DPS最高'}]"/></label>
   <label>伤害 <UiSelect v-model="metric" label="伤害" :disabled="busy" :options="damageOptions"/></label>
   <label>计算方式 <UiSelect v-model="computeBackend" label="计算方式" :disabled="busy" :options="nativeBackends"/></label>
   <label>结果套数 <TeamNumberInput v-model="count" :min="1" :disabled="busy" aria-label="结果套数"/></label>
   <TeamSearchIntensity v-model="searchIntensity" class="optimization-intensity" :levels="searchLevels" :disabled="busy"/>
   <label>最低圣遗物等级 <TeamNumberInput v-model="minLevel" :min="0" :max="20" :disabled="busy" aria-label="最低圣遗物等级"/></label>
   <UiCheckbox v-if="members.some(p=>p.weapon.name==='BlackTassel')" v-model="enemyIsSlime" :disabled="busy">敌人为史莱姆</UiCheckbox>
   <UiCheckbox v-if="members.some(p=>p.weapon.name==='SwordOfNarzissenkreuz')" v-model="narzissenkreuzEnabled" :disabled="busy">计算水仙十字追加</UiCheckbox>
  </div>
  <div class="actions">
   <UiButton variant="primary" :disabled="!busy && !axisReady" @click="busy ? reopenProgress() : run('optimize')">{{ busy?'查看进度':'开始计算' }}</UiButton>
   <UiButton :disabled="busy||!axisReady||!canEvaluate" @click="run('evaluate')">计算当前配装</UiButton>
   <UiButton v-if="canRestoreEquipment" :disabled="busy" @click="restoreEquipment">恢复原装备</UiButton>
   <UiCheckbox v-model="debug">Debug</UiCheckbox><UiButton v-if="debug&&lastInput" @click="exportDebug">导出Debug</UiButton>
  </div>
  </section>
  <UiAlert v-if="nativePreview.preview.value?.duration===0" tone="warning">动作轴时长为 0 秒，请在管理计算配置中添加动作。</UiAlert>
  <UiAlert v-if="gamePanels.error" tone="error">{{ gamePanels.error }}</UiAlert>
  <UiAlert v-if="nativePreview.error.value" tone="error">{{ nativePreview.error.value }}</UiAlert>
  <UiAlert v-if="error" tone="error">{{ error }}</UiAlert>
  <CalcErrorDialog v-model="errorDialog" :message="error" @export="exportDebug"/>
  <template v-if="output">
   <section class="dps-card result-card">
   <header class="card-heading"><h3><i-ep-data-analysis/>计算结果</h3><UiButton @click="showResults=true">查看搭配结果</UiButton></header>
   <div v-if="selected" class="summary"><div class="metric-total"><span>总伤害</span><strong>{{ number(selected[sortMetric]) }}</strong></div><div class="metric-dps"><span>DPS</span><strong>{{ number(selected[sortMetric]/selected.duration) }}</strong></div><div class="metric-time"><span>轴长</span><strong>{{ number(selected.duration) }}<small>s</small></strong></div></div>
   <div class="result-toolbar"><div class="metric-switch"><button v-for="[key,title] in damageModes" :key="key" :class="{active:sortMetric===key}" :aria-pressed="sortMetric===key" @click="sortMetric=key">{{ title }}</button></div><label v-if="!output.manual" class="selection">当前搭配 <TeamNumberInput :model-value="selectedIndex" :min="1" :max="output.results.length" :precision="0" aria-label="当前搭配" @update:model-value="selectResult($event-1)"/></label></div>
   <div v-if="!output.manual" class="result-meta"><span>已评估 {{ output.evaluated_teams }} 组</span><span v-if="output.legal_teams!=null">合法组合 {{ output.legal_teams }} 组</span><span v-else-if="output.feasible_teams!=null">已找到合法组合 {{ output.feasible_teams }} 组</span><span>保留 {{ output.results.length }} 套</span><span v-if="output.search_stats">剪枝 {{ output.search_stats.pruned_nodes }} 个分支</span><span v-if="output.search_stop_reason==='stopped'">已停止并保留结果</span><span v-else-if="output.search_stop_reason==='time_limit'">搜索时间已到</span><span v-else-if="output.search_stats">{{ output.search_complete?'搜索完成':'有限预算结果' }}</span><span v-if="resultHasFurina && selected.fanfare!=null">最高气氛 {{ number(selected.fanfare) }}</span></div>
   <div v-if="selected" class="contribution-list"><div v-for="(role,r) in roles" :key="role" class="contribution-row"><button class="contribution-person" @click="editingRole=r"><img :src="characterData[role].avatar" alt=""/><span>{{ labels[r] }}</span></button><div class="contribution-damage"><div class="contribution-track"><span :style="{width:damageShares[r]+'%',background:elementColors[characterData[role].element]}"/></div><strong>{{ number(selected.character_damage[r][sortMetric]) }} <small>（{{ number(damageShares[r]) }}%）</small></strong></div><div class="contribution-equipment"><span>C{{ selected.profiles[r].character.constellation }} · R{{ selected.profiles[r].weapon.refine }} {{ locale[weaponData[selected.profiles[r].weapon.name].nameLocale] }}</span><span>{{ resultSetLabel(r) }}</span></div></div></div>
   </section>
   <section class="dps-card builds-card"><header class="card-heading"><h3><i-ep-box/>四人装备</h3>
    <div class="actions">
     <UiButton variant="primary" size="small" :disabled="busy || detailBusy || loadoutBusy || !completeTeam" @click="queueTeam"><i-ep-plus/>四人加入换装队列</UiButton>
     <UiButton size="small" @click="queueOpen=true">换装队列 · {{ loadouts.entries.length }}</UiButton>
    </div>
   </header>
   <section v-for="(role,r) in roles" :key="role" class="result-member">
    <h3>{{ labels[r] }} <span v-if="selected" class="damage">期望 {{ number(selected.character_damage[r].expectation) }} · 暴击 {{ number(selected.character_damage[r].critical) }} · 非暴击 {{ number(selected.character_damage[r].non_critical) }}</span></h3>
    <div v-if="displayPanels" class="build-panel"><span>攻击力 {{ number(panelSum(displayPanels[r].atk)) }}</span><span>生命值上限 {{ number(panelSum(displayPanels[r].hp)) }}</span><span>暴击率 {{ number(panelSum(displayPanels[r].critical)*100) }}%</span><span>暴击伤害 {{ number(panelSum(displayPanels[r].critical_damage)*100) }}%</span><span>元素充能效率 {{ number(panelSum(displayPanels[r].recharge)*100) }}%</span></div>
    <TeamArtifactGear :key="equipmentRoster[r].uid" :entry="equipmentRoster[r]" :roster="equipmentRoster" :items="equipmentItems"
     :available-set="availableArtifactSet" :disabled="busy||detailBusy"
     @equip="(slot,item)=>equipPiece(r,slot,item)"/>
   </section>
   </section>
   <p v-if="detailBusy" role="status">正在计算明细…</p>
   <team-dps-events v-if="selectedTrace" :trace="selectedTrace" :labels="labels" @hit-selected="openEventHit"/>
   <template v-else-if="selected">
   <TeamDisclosure class="dps-card detail-card" title="逐段伤害">
    <div class="team-table-scroll detail-table-scroll">
     <table class="team-data-table hit-table" aria-label="逐段伤害">
      <thead><tr><th>时间</th><th>角色</th><th>技能</th><th v-for="[key,title] in damageModes" :key="key">{{ title }}</th></tr></thead>
      <tbody>
       <tr v-for="(row,i) in selected.hits" :key="i" class="team-table-action" @click="openHitAnalysis(row)">
        <td>{{ number(row.time) }}</td><td>{{ labels[row.role] }}</td><td>{{ row.label }}</td>
        <td v-for="[key] in damageModes" :key="key"><UiButton class="team-table-link" @click.stop="openHitAnalysis(row)">{{ number(row[key]) }}</UiButton></td>
       </tr>
       <tr v-if="!selected.hits?.length"><td colspan="6" class="team-data-empty">暂无数据</td></tr>
      </tbody>
     </table>
    </div>
   </TeamDisclosure>
   <TeamDisclosure class="dps-card detail-card" title="血量变动">
    <UiSelect v-if="selected.health_branches" :model-value="String(healthBranch)" label="血量变动"
     :options="selected.health_branches.map((b,i)=>({value:String(i),label:b.label+'（'+number(b.probability*100)+'%）'}))" @update:model-value="healthBranch=Number($event)"/>
    <div class="team-table-scroll detail-table-scroll">
     <table class="team-data-table health-table" aria-label="血量变动">
      <colgroup><col style="width:75px"/><col style="width:180px"/><col v-for="label in labels" :key="label" style="width:190px"/><col v-if="resultHasFurina" style="width:80px"/><col v-if="resultHasFurina" style="width:95px"/><col style="width:110px"/><col style="width:110px"/><col style="width:120px"/></colgroup>
      <thead><tr><th>时间</th><th>事件</th><th v-for="label in labels" :key="label">{{ label }}</th><th v-if="resultHasFurina">气氛</th><th v-if="resultHasFurina">二命溢出</th><th>实际回血</th><th>溢出治疗</th><th>清除生命之契</th></tr></thead>
      <tbody>
       <tr v-for="(row,i) in selectedHealth" :key="i">
        <td>{{ number(row.time) }}</td><td>{{ row.label }}</td>
        <td v-for="(label,r) in labels" :key="label"><span class="health-values">{{ number(row.hp[r]) }} / {{ number(row.maxHP[r]) }}</span><small class="health-ratio">{{ number(row.ratios[r]*100) }}%</small></td>
        <td v-if="resultHasFurina">{{ number(row.fanfare) }}</td><td v-if="resultHasFurina">{{ number(row.overflow) }}</td>
        <td><span v-if="row.healing">{{ number(row.healing.amount) }}</span></td><td><span v-if="row.healing">{{ number(panelSum(row.healing.overheals)) }}</span></td><td><span v-if="row.healing">{{ number(panelSum(row.healing.absorbedAmounts)) }}</span></td>
       </tr>
       <tr v-if="!selectedHealth.length"><td :colspan="resultHasFurina?11:9" class="team-data-empty">暂无数据</td></tr>
      </tbody>
     </table>
    </div>
   </TeamDisclosure>
   </template>
  </template>
  <TeamDialog v-model="showHitAnalysis" title="伤害构成" width="min(1440px, 96vw)" viewport>
   <template v-if="activeHit">
    <div class="hit-context">
     <strong>{{ labels[activeHit.hit.role] }} · {{ number(activeHit.hit.time) }}秒 · {{ activeHit.hit.label }} · 第{{ activeHit.hit.part+1 }}段</strong>
     <span v-if="activeHit.probability!==undefined">该事件状态概率 {{ teamProbabilityText(activeHit.probability) }}</span>
     <span v-if="resultHasFurina&&activeHitState.fanfare!==undefined">气氛 {{ number(activeHitState.fanfare) }} · 二命溢出 {{ number(activeHitState.furina_overflow) }}</span>
     <UiSelect v-if="activeHit.hit.branches" :model-value="String(hitBranch)" label="伤害构成" :options="activeHit.hit.branches.map((b,i)=>({value:String(i),label:b.label+'（'+number(b.probability*100)+'%）'}))"
      @update:model-value="hitBranch=Number($event);showHitBranch()"/>
    </div>
    <damage-analysis shadcn ref="hitAnalysisComponent" :enemy-config="activeHit.enemy" :character-level="activeHit.character.level" :character-name="activeHit.character.name"/>
   </template>
  </TeamDialog>
  <TeamDialog v-model="showMemberSettings" :title="labels[settingsRole]+' · 配装设置'" width="min(720px, 94vw)"
   :return-focus="() => memberSettingsTrigger?.$el.focus({preventScroll:true})">
   <fieldset class="team-fieldset member-settings team-dialog-content" :disabled="busy">
    <TabsRoot v-model="settingsTab" class="team-tabs">
     <TabsList class="team-tabs-list" aria-label="配装设置"><TabsTrigger class="team-tab" value="constraints">配装限制</TabsTrigger><TabsTrigger class="team-tab" value="effects">圣遗物效果参数</TabsTrigger></TabsList>
     <TabsContent value="constraints" class="team-constraint-fields">
      <div class="team-form-item team-set-field">
       <span class="team-field-label">套装</span>
       <TeamSearchChoice v-model="members[settingsRole].constraint.setNames" label="套装" placeholder="任意套装"
        :options="artifactSetChoices" :disabled="busy"/>
       <ArtifactSetModeCheckboxes v-model="members[settingsRole].constraint.setTypes"
        :named="members[settingsRole].constraint.setNames.length > 0" :disabled="busy"/>
      </div>
      <div v-for="[field,pos,title] in mainFilters" :key="field" class="team-form-item"><span class="team-field-label">{{ title }}</span><select-artifact-main-stat shadcn v-model="members[settingsRole].filter[field]" :position="pos" :multiple="true" :include-any="false" placeholder="任意主词条"/></div>
      <PanelRangeBasis />
      <div v-for="[field,title,factor] in statFilters" :key="field" class="team-form-item">
       <span class="team-field-label">{{ title }}</span>
       <TeamNumberInput :model-value="factor===100 ? Number((members[settingsRole].constraint[field]*factor).toPrecision(15)) : members[settingsRole].constraint[field]"
        :min="0" :aria-label="title" @update:model-value="members[settingsRole].constraint[field]=$event/factor"/>
      </div>
     </TabsContent>
     <TabsContent value="effects"><artifact-config :key="settingsRole" v-model="members[settingsRole].artifactConfig" :exclude-sets="excludedArtifactConfigs"/></TabsContent>
    </TabsRoot>
   </fieldset>
  </TeamDialog>
  <TeamDialog v-model="showEnemy" title="敌人设置" width="650px"
   :return-focus="() => enemySettingsTrigger?.$el.focus({preventScroll:true})">
   <div class="team-dialog-content">
    <enemy-config v-model="enemyConfig" shadcn row-layout/>
    <div class="controls enemy-extra-controls">
     <UiCheckbox v-model="frozen" :disabled="busy">敌人可冻结</UiCheckbox>
     <label>敌人数 <TeamNumberInput v-model="enemyCount" :min="1" :precision="0" :disabled="busy" aria-label="敌人数"/></label>
     <label>统计目标 <UiSelect v-model="damageScope" label="统计目标" :disabled="busy" :options="[{value:'single',label:'单个敌人'},{value:'all',label:'全部敌人'}]"/></label>
    </div>
   </div>
  </TeamDialog>
  <TeamDialog :model-value="busy&&showProgress" title="计算进度" width="560px" prevent-outside hide-close @escape-key-down="$event.preventDefault()">
   <div class="search-progress-heading">
    <p role="status"><span aria-hidden="true"/>{{ teamDpsProgressText(displayProgress) }}</p>
    <span v-if="activeSearchLevel"><strong>{{ activeSearchLevel.label }}</strong> · {{ activeSearchLevel.time }}</span>
   </div>
   <TeamProgress :model-value="progressPercent" :label="searchActive&&activeSearchLevel?.ms!==null ? '剩余搜索时间' : '计算进度'" :value-text="searchTimeText"/>
   <dl class="search-progress-metrics">
    <div><dt>当前最高 DPS</dt><dd>{{ progress.best_dps==null?'—':number(progress.best_dps) }}</dd></div>
    <div><dt>已评估</dt><dd>{{ number(progress.evaluated_teams) }} <small>组</small></dd></div>
   </dl>
   <div class="search-progress-details">
    <span>已用总时间 {{ duration(elapsed) }}</span>
    <span v-if="progress.phase==='compile'&&progress.eta_ms!=null">构图预计剩余 {{ formatComputeTime(progress.eta_ms) }}</span>
    <span v-if="progress.visited_nodes">已访问 {{ number(progress.visited_nodes) }} 个节点 · 剪枝 {{ number(progress.pruned_nodes) }} 个分支</span>
   </div>
   <template #footer><div class="search-progress-actions">
    <UiButton @click="backgroundCalculation">后台计算</UiButton>
    <UiButton variant="danger" @click="cancelCalculation">取消计算</UiButton>
    <UiButton v-if="canStopSearch||stopping" variant="primary" :loading="stopping" @click="stopCalculation">停止并保留结果</UiButton>
   </div></template>
  </TeamDialog>
  <TeamResultsDialog v-model:visible="showResults" v-model:sort-metric="sortMetric"
    :damage-modes="damageModes" :results="sortedResults" :selected-index="output?.manual ? 0 : selectedIndex"
    :roles="roles" :labels="labels" :items="resultContext?.items" :element-colors="elementColors"
    @select="selectResult" />
 </div>
</template>
<script setup lang="ts">
import './team-dps-theme.css'
import {TabsRoot,TabsList,TabsContent,TabsTrigger} from 'radix-vue'
import UiButton from '@/components/ui/UiButton.vue'
import UiSelect from '@/components/ui/UiSelect.vue'
import UiCheckbox from '@/components/ui/UiCheckbox.vue'
import ArtifactSetModeCheckboxes from '@/components/select/ArtifactSetModeCheckboxes.vue'
import UiAlert from '@/components/ui/UiAlert.vue'
import TeamDialog from './TeamDialog.vue'
import TeamResultsDialog from './TeamResultsDialog.vue'
import {teamDamageShare} from './team-results-presentation.mjs'
import TeamDisclosure from './TeamDisclosure.vue'
import TeamNumberInput from './TeamNumberInput.vue'
import TeamSlider from './TeamSlider.vue'
import TeamSearchChoice from './TeamSearchChoice.vue'
import PanelRangeBasis from '@/components/display/PanelRangeBasis.vue'
import TeamProgress from './TeamProgress.vue'
import {ref,shallowRef,computed,watch,nextTick,onBeforeUnmount,onDeactivated,onActivated} from 'vue'
import {usePresetStore} from '@/store/pinia/preset'
import {useArtifactStore} from '@/store/pinia/artifact'
import {useAccountStore} from '@/store/pinia/account'
import {useMiyousheStore} from '@/store/pinia/miyoushe'
import {artifactSetSelectionError, convertPresetToWasmInterface, teamPresetConflicts} from '@/utils/preset'
import {slotLabels} from '@/import/uid-import-review.mjs'
import {AUTO_WEAPON_FIELDS,AUTO_ARTIFACT_SETS} from '../../../beta-data/equipment-axis-rules.mjs'
import {teamDpsWeaponAvailable,teamDpsArtifactAvailable,INCOMPLETE_ARTIFACT_SETS} from '../../../beta-data/team-dps-equipment-support.mjs'
import {MANUAL_WEAPON_OPTIONS,defaultWeaponOptions,WIDSITH_THEMES} from '../../../beta-data/team-dps-weapon-options.mjs'
import {showGamePanel} from '@/store/panel-display.mjs'
import {nativeRoster} from '@/native/roster.mjs'
import {useNativeResult} from '@/native/use-result.mjs'
import {convertArtifact,convertArtifactName} from '@/utils/converter'
import {teamDps} from '@/native/team_dps'
import {loadouts, queueOpen, enqueueBuilds, busy as loadoutBusy} from '@/store/artifact-loadout.mjs'
import {canExportArtifactLoadout} from '@/algorithms/artifact-loadout-export.mjs'
import {nativeDevices} from '../../native/client.mjs'
import {nativeAnalysis} from '../../native/analysis.mjs'
import {traceLabels,teamDevices,sessionBackend} from './native-axis.mjs'
import {useNativePreview} from './native-preview.mjs'
import {changeTeamConstellation,defaultTeamCharacter} from '../../../beta-data/team-dps-character-rules.mjs'
import {teamDpsObjectiveValue} from '../../../beta-data/team-dps-numeric-rules.mjs'
import {TEAM_DPS_RESULT_VERSION,canRestoreTeamDpsResult,createTeamDpsResultPacker,unpackTeamDpsResult,teamDamageAnalysis,teamProbabilityText} from '../../../beta-data/team-dps-result-view.mjs'
import {exportTeamDpsResult} from '../../native/team-dps-result-export.mjs'
import {usageStatsDebugInfo, recordUsage, recordUsageUnlessCancelled, recordCharacterUsage} from '../../usage-stats/index.mjs'
import {isNative,saveText} from '@/platform/native.mjs'
import {patchDebugInfo} from '../../platform/patch-info.mjs'
import {normalizeEnemy} from '../../../beta-data/enemy-interface.mjs'
import TeamDpsEvents from './TeamDpsEvents.vue'
import TeamSearchIntensity from './TeamSearchIntensity.vue'
import {useEnemy} from '@/composables/enemy'
import EnemyConfig from '@/pages/NewArtifactPlanPage/EnemyConfig.vue'
import ArtifactConfig from '@/pages/NewArtifactPlanPage/ArtifactConfig.vue'
import {upgradeArtifactConfig} from '@/utils/artifacts'
import CalcErrorDialog from '@/components/CalcErrorDialog.vue'
import TeamArtifactGear from './TeamArtifactGear.vue'
import DamageAnalysis from '@/components/display/DamageAnalysis'
import SelectWeaponLevel from '@/components/select/SelectWeaponLevel.vue'
import CharacterWeaponPicker from '@/components/select/CharacterWeaponPicker.vue'
import CharacterConstellation from '@/components/import/CharacterConstellation.vue'
import CharacterTalentCards from '@/components/import/CharacterTalentCards.vue'
import WeaponDisplay from '@/components/display/WeaponDisplay.vue'
import {characterSignatureWeapons} from '@/utils/weapon'
import {characterLevelLabel} from '@/utils/character-level.mjs'
import SelectCharacterLevel from '@/components/select/SelectCharacterLevel.vue'
import SelectArtifactMainStat from '@/components/select/SelectArtifactMainStat.vue'
import ItemConfig from '@/components/config/ItemConfig.vue'
import {characterData} from '@/assets/character'
import {weaponData,weaponByType} from '@/assets/weapon'
import {artifactsData} from '@/assets/artifacts'
import locale from '@/i18n/generated/zh-cn.json'
import {TEAM_ACTION_RULES_VERSION} from '../../../beta-data/team-engine/action-config.mjs'
import {characterPackages} from '../../../beta-data/team-engine/character-packages.mjs'
import {calculationHistory,calculationState,showCalculationNotice} from '@/store/calculation-history'
import {historyMembers,buildIds} from '@/algorithms/calculation-history.mjs'
import {formatComputeTime} from '@/algorithms/optimization-results.mjs'
import {teamDpsProgressText,teamDpsProgressValue,teamDpsSearchActive,teamDpsSearchRemaining,teamDpsDisplayProgress} from '../../../beta-data/team-dps-progress.mjs'
const props=defineProps<{configuration:any,taskKey:number,tasks:Record<string,any>,axisFileName:string,historyDetail?:any}>()
const axisDurationMs=computed(()=>(nativePreview.preview.value?.duration??0)*1000)
const axisReady=computed(()=>axisDurationMs.value>0)
const engineRulesVersion=TEAM_ACTION_RULES_VERSION
const emit=defineEmits(['save-task'])
const roles=props.configuration.members.map((m:any)=>m.character),labels=roles.map((role:string)=>locale[characterData[role].nameLocale])
const damageModes=[['expectation','期望伤害'],['critical','暴击伤害'],['non_critical','非暴击伤害']] as const
const damageOptions=damageModes.map(([value,label])=>({value,label}))
const refineOptions=Array.from({length:5},(_,i)=>({value:String(i+1),label:String(i+1)}))
const statFilters:[string,string,number][]=[['minRecharge','最低充能效率 %',100],['minCritical','最低暴击率 %',100],['minCriticalDamage','最低暴击伤害 %',100],['minElementalMastery','最低元素精通',1]]
const mainFilters=[['sandMainStats','sand','时之沙'],['gobletMainStats','cup','空之杯'],['headMainStats','head','理之冠']]
const elementColors:Record<string,string>={Hydro:'#7eb8ff',Cryo:'#87e4df',Pyro:'#ff9a81',Electro:'#c0a2ff',Anemo:'#77d8bd',Geo:'#e8c77d',Dendro:'#b3d975'}
const panelFields:[string,string,number][]=[['hp','生命值上限',1],['atk','攻击力',1],['def','防御力',1],['elemental_mastery','元素精通',1],['critical','暴击率',100],['critical_damage','暴击伤害',100],['recharge','元素充能效率',100],['healing_bonus','治疗加成',100]]
const presetStore=usePresetStore(),artifactStore=useArtifactStore(),accountStore=useAccountStore(),mys=useMiyousheStore()
const {enemyConfig}=useEnemy(),showEnemy=ref(false),frozen=ref(true),enemyIsSlime=ref(false)
const enemySettingsTrigger=ref<InstanceType<typeof UiButton>|null>(null)
const memberSettingsTrigger=ref<InstanceType<typeof UiButton>|null>(null)
const enemyCount=ref(1),damageScope=ref('single'),narzissenkreuzEnabled=ref(true)
const availableWeapons=(role:string)=>weaponByType[characterData[role].weapon].filter((w:any)=>teamDpsWeaponAvailable(w.name))
const availableSets=Object.values(artifactsData).filter((s:any)=>teamDpsArtifactAvailable(s.name2)).sort((a:any,b:any)=>b.maxStar-a.maxStar)
const artifactSetChoices=availableSets.map((s:any)=>({value:s.eng,label:locale[s.nameLocale]}))
const availableArtifactSet=(name:string)=>teamDpsArtifactAvailable(convertArtifactName(name))
const excludedArtifactConfigs=[...AUTO_ARTIFACT_SETS,...Object.keys(INCOMPLETE_ARTIFACT_SETS)]
const weaponConditions=ref(roles.map(()=>defaultWeaponOptions())),widsithMode=ref(roles.map(()=>'average'))
const manualWeaponConfigs=(r:number)=>MANUAL_WEAPON_OPTIONS[members.value[r].weapon.name]||[]
const params=(name:string,configs:any[])=>configs?.length?{[name]:Object.fromEntries(configs.map(c=>[c.name,c.default]))}:'NoConfig'
function fresh(role:string){const name=characterPackages[role].defaultWeapon;return {character:{...defaultTeamCharacter(role),params:params(role,characterData[role].config)},weapon:{name,level:90,ascend:false,refine:1,params:params(name,weaponData[name].configs)},artifactIds:[],artifactEffectMode:'custom',artifactConfig:upgradeArtifactConfig({}),buffs:[],constraint:{setNames:[],minRecharge:1,minCritical:0,minCriticalDamage:0,minElementalMastery:0},filter:{sandMainStats:[],gobletMainStats:[],headMainStats:[]}}}
const names=ref(['','','','']),members=ref<any[]>(roles.map(fresh))
const nativePreview=useNativePreview(()=>[props.configuration,members.value.map(p=>p.character)])
const editingRole=ref(0),editingMember=computed(()=>members.value[editingRole.value])
const editingCharacterEntry = computed(() => {
 const {name, constellation, skill1, skill2, skill3} = editingMember.value.character
 return {characterName:name, element:characterData[name].element, constellation, talentLevels:[skill1+1, skill2+1, skill3+1]}
})
const weaponPickerOpen = ref(false)
const weaponPickerTrigger = ref<InstanceType<typeof UiButton>|null>(null)
watch(editingRole, () => { weaponPickerOpen.value = false })
function changeTalentLevels([normal, skill, burst]: number[]) {
 const character = editingMember.value.character
 // The team input stores effective talent levels with zero-based indices.
 character.skill1 = normal - 1
 character.skill2 = skill - 1
 character.skill3 = burst - 1
}
const weaponConfigs=(r:number)=>{const name=members.value[r].weapon.name;return (weaponData[name].configs||[]).filter((c:any)=>!AUTO_WEAPON_FIELDS[name]?.includes(c.name))}
const searchLevels=[{label:'即时',time:'5 秒',ms:5000},{label:'低',time:'10 秒',ms:10000},{label:'中',time:'20 秒',ms:20000},
 {label:'高',time:'1 分钟',ms:60000},{label:'极高',time:'2 分钟',ms:120000},{label:'Ultra',time:'无上限',ms:null}] as const
const defaultSearchIntensity=2
const objective=ref('damage'),metric=ref('expectation'),sortMetric=ref<(typeof damageModes)[number][0]>('expectation'),count=ref(100),searchIntensity=ref(defaultSearchIntensity),minLevel=ref(0),initialHp=ref([100,100,100,100]),healthBranch=ref(0)
const computeBackend=ref('cpu')
const nativeBackends=ref(teamDevices([]))
nativeDevices().then(({gpu,gpu_error})=>{
 if(gpu_error)console.error(gpu_error)
 nativeBackends.value=teamDevices(gpu)
}).catch(reason=>{console.error(reason);error.value=reason.message})
const errorDialog=ref(false)
const busy=ref(false),detailBusy=ref(false),error=ref(''),debug=ref(false),output=shallowRef<any>(null),selectedIndex=ref(1),showResults=ref(false)
const showProgress=ref(false)
let backgrounded=false,pageActive=true
function backgroundCalculation(){backgrounded=true;showProgress.value=false}
function reopenProgress(){backgrounded=false;showProgress.value=true}
function cancelCalculation(){controller?.abort();showProgress.value=false}
function stopCalculation(){
 const job=calculationState.active;
 if(job?.kind==='team'&&job.accountId===taskAccount)calculationHistory.stop(job.accountId,job.id);
}
onActivated(()=>{pageActive=true;autoLoad()})
const resultContext=shallowRef<any>(null)
const resultHasFurina=computed(()=>resultContext.value?.input.single_interfaces.some((p:any)=>p.character.name==='Furina'))
const panelProfile=computed(()=>resultContext.value?.input.single_interfaces[editingRole.value])
const showMemberSettings=ref(false),settingsRole=ref(0),settingsTab=ref('constraints')
function openMemberSettings(r:number){settingsRole.value=r;settingsTab.value='constraints';showMemberSettings.value=true}
const showHitAnalysis=ref(false),activeHit=shallowRef<any>(null),hitBranch=ref(0),hitAnalysisComponent=shallowRef<InstanceType<typeof DamageAnalysis>|null>(null)
const activeHitState=computed(()=>activeHit.value?.hit.branches?activeHit.value.hit.branches[hitBranch.value]:activeHit.value?.hit)
const clock=ref(0),started=ref(0),progress=ref<any>({evaluated_teams:0,total_teams:0,remaining_teams:0,eta_ms:null})
const activeSearchLevel=shallowRef<(typeof searchLevels)[number]|null>(null)
let controller:AbortController|null=null,detailController:AbortController|null=null,timer:ReturnType<typeof setInterval>|null=null,lastInput:any=null,loadedUid:string|null=null
const taskAccount=accountStore.currentAccountId.value
let restoringTask=false,taskRestored=false
watch(error,message=>{if(message)errorDialog.value=true})
// An adapter index is local to this machine. Keep it out of portable task
// settings. The request stored with a completed result still records its device.
const taskFields={names,members,editingRole,enemyConfig,frozen,enemyIsSlime,enemyCount,damageScope,narzissenkreuzEnabled,weaponConditions,widsithMode,objective,metric,sortMetric,count,searchIntensity,minLevel,initialHp,selectedIndex,healthBranch,debug}
const clone=(value:any)=>JSON.parse(JSON.stringify(value))
const readTaskFields=()=>JSON.stringify(Object.fromEntries(Object.entries(taskFields).map(([key,value])=>[key,value.value])))
const taskDefaults=readTaskFields()
function applyTaskFields(fields:any){
 computeBackend.value='cpu'
 for(const [key,value]of Object.entries(taskFields))value.value=key==='searchIntensity'&&!(key in fields)?defaultSearchIntensity:fields[key];
}
const packResult=createTeamDpsResultPacker()
let savedFields='',savedResult:any=null,savedContext:any=null
function rememberTask(fields:string){
 savedFields=fields;
 savedResult=output.value;
 savedContext=resultContext.value;
}
function saveTask(){
 if(accountStore.applyingCloud.value||restoringTask||loadedUid===null||accountStore.currentAccountId.value!==taskAccount)return;
 const fields=readTaskFields(),context=resultContext.value;
 const resultChanged=output.value!==savedResult||context!==savedContext;
 if(!resultChanged&&fields===savedFields)return;
 const state= {fields:JSON.parse(fields)};
 if(resultChanged)Object.assign(state,
  clone({axis:props.configuration,engineRulesVersion,resultVersion:TEAM_DPS_RESULT_VERSION,context:context?{...context,items:[...context.items]}:null,lastInput}),
  {output:packResult(output.value)});
 rememberTask(fields);
 emit('save-task',{key:props.taskKey,accountId:taskAccount,uid:loadedUid,state,fieldsOnly:!resultChanged});
}
function restoreTask(uid:string){
 const saved=props.tasks?.[uid];restoringTask=true;taskRestored=!!saved;
 const fields=saved?clone(saved.fields):JSON.parse(taskDefaults);
 applyTaskFields(fields);
 if(saved){
  lastInput=saved.lastInput;
  if(canRestoreTeamDpsResult(saved,props.configuration,engineRulesVersion)){
   output.value=unpackTeamDpsResult(saved.output);resultContext.value=saved.context?{...clone(saved.context),items:new Map(clone(saved.context.items))}:null;
  }
  const results=output.value?.results;
  if(!Number.isInteger(selectedIndex.value)||selectedIndex.value<1||selectedIndex.value>(results?.length||1)){
   selectedIndex.value=1;
   healthBranch.value=0;
   if(results?.length)applyEquipment(results[0].artifacts.map(buildIds));
  }
 }
 rememberTask(readTaskFields());
 restoringTask=false;
}
const rolePresets=(role:string)=>presetStore.allFlat.value.filter(p=>p.item.character.name===role&&teamDpsWeaponAvailable(p.item.weapon.name))
function clearResults(){if(busy.value)backgroundCalculation();detailController?.abort();detailBusy.value=false;output.value=null;resultContext.value=null;showResults.value=false;showHitAnalysis.value=false;activeHit.value=null;error.value=''}
function loadPreset(r:number){clearResults();const item=JSON.parse(JSON.stringify(presetStore.presets.value[names.value[r]].item));item.constraint={minRecharge:1,minCritical:0,minCriticalDamage:0,minElementalMastery:0,...item.constraint,setNames:(item.constraint?.setNames||[]).filter(availableArtifactSet)};item.filter={sandMainStats:[],gobletMainStats:[],headMainStats:[],...item.filter};item.artifactConfig=upgradeArtifactConfig(item.artifactConfig||{});item.artifactEffectMode='custom';members.value[r]=item}
function sameEquipment(a?:number[],b?:number[]){
 return a===b||!!(a&&b&&a.length===b.length&&a.every((id,i)=>id===b[i]))
}
function selectMemberPreset(r:number,name:string){
 if(names.value[r]!==name){
  names.value[r]=name;
  return;
 }
 // Reselecting the same preset does not trigger the name watcher. Keep manual edits.
 const member=members.value[r],ids=presetStore.presets.value[name].item.artifactIds;
 if(sameEquipment(member.artifactIds,ids))return;
 clearResults();
 member.artifactIds=ids?.slice();
 delete member.originalEquipment;
}
function changeWeapon(r:number,name:string){
 const weapon = members.value[r].weapon
 if (weapon.name === name) return
 weapon.name = name
 weapon.params = params(name,weaponData[name].configs)
}
function setLevel(x:any,v:string){x.level=parseInt(v);x.ascend=v.includes('+')}
function autoLoad(){
 const uid=mys.selectedUid.value||'';
 if(loadedUid!==uid){saveTask();clearResults();loadedUid=uid;restoreTask(uid)}
 if(taskRestored)return;
 for(let r=0;r<4;r++){
  if(names.value[r]&&presetStore.presets.value[names.value[r]])continue;
  const presets=rolePresets(roles[r]),entry=mys.data.value.entries.find((e:any)=>String(e.uid)===uid&&presets.some(p=>p.name===e.presetName));
  names.value[r]=entry?.presetName||(!uid?presets[0]?.name:'')||'';
 }
}
const canEvaluate=computed(()=>members.value.every(p=>{
 return (p.artifactIds??[]).every((id:number|null)=>{
  if(id==null || id===-1)return true
  const item=artifactStore.artifacts.value.get(id)
  return item && availableArtifactSet(item.setName)
 })
}))
const selected=computed(()=>output.value?.manual ? output.value.manual.result : output.value?.results[selectedIndex.value-1])
const damageShares=computed(()=>selected.value.character_damage.map((member:any)=>
 teamDamageShare(member[sortMetric.value],selected.value[sortMetric.value])))
const selectedTrace=computed(()=>{
 const trace=selected.value?.eventTrace
 return trace?traceLabels(props.configuration,trace):trace
})
const selectedHealth=computed(()=>selected.value?.health_branches?selected.value.health_branches[healthBranch.value].health:selected.value?.health||[])
const equipmentIds=computed(()=>output.value?.manual?.ids ?? selected.value?.artifacts.map(buildIds))
const equipmentRoster=computed(()=>roles.map((role:string,r:number)=>({
 key:role,characterName:role,avatar:characterData[role].avatar,label:labels[r],
 uid:mys.selectedUid.value,artifactIds:equipmentIds.value[r],
})))
const equipmentItems=computed(()=>{
 const manual=output.value?.manual
 if(!manual)return resultContext.value.items
 const items=new Map(resultContext.value.items)
 for(const piece of manual.pieces)items.set(piece.id,piece)
 return items
})
const selectedItems=computed(()=>equipmentIds.value?.map((ids:any[])=>ids
 .filter(id=>id!=null&&id!==-1)
 .map(id=>equipmentItems.value.get(id)))??[])
const gamePanels=useNativeResult((signal:AbortSignal)=>{
 if(!showGamePanel.value || !selected.value?.panels)return null
 return Promise.all(selected.value.profiles.map((profile:any,r:number)=>
  nativeRoster({...profile,artifacts:selectedItems.value[r].map(convertArtifact)},{signal})))
})
const displayPanels=computed(()=>showGamePanel.value?gamePanels.value.value:selected.value?.panels)
const completeTeam=computed(()=>selectedItems.value.length===roles.length && selectedItems.value.every(canExportArtifactLoadout))
function queueTeam(){
 const builds=selectedItems.value.map((items:any[],i:number)=>({
  character:selected.value.profiles[i].character, weapon:selected.value.profiles[i].weapon,
  items, name:labels[i], artifacts:items.map(item=>convertArtifact(item)),
  setLabel:(setName:string)=>locale[artifactsData[setName].nameLocale],
 }))
 return enqueueBuilds(builds)
}
function resultSetLabel(r:number){const counts=new Map<string,number>();for(const a of selectedItems.value[r])counts.set(a.setName,(counts.get(a.setName)||0)+1);return [...counts].map(([name,n])=>`${locale[artifactsData[name].nameLocale]} ×${n}`).join(' / ')}
const sortedResults=computed(()=>{const rows=(output.value?.results||[]).map((result:any,index:number)=>({result,index})),target=output.value?.objective??resultContext.value?.input?.team_dps?.objective??'damage';rows.sort((a:any,b:any)=>teamDpsObjectiveValue(b.result,target,sortMetric.value)-teamDpsObjectiveValue(a.result,target,sortMetric.value));return rows.map((row:any,i:number)=>({...row,rank:i+1}))})
const panelSum=(values:any)=>Object.values(values||{}).reduce((n:number,v:any)=>n+v,0)
const number=(n:number)=>n.toLocaleString('zh-CN',{maximumFractionDigits:2})
const duration=(ms:number)=>{const s=Math.max(0,Math.floor(ms/1000));return `${Math.floor(s/60).toString().padStart(2,'0')}:${(s%60).toString().padStart(2,'0')}`}
const elapsed=computed(()=>clock.value-started.value)
const searchClock=computed(()=>performance.timeOrigin+clock.value)
const stopping=computed(()=>busy.value&&calculationState.active?.stopping===true)
const displayProgress=computed(()=>teamDpsDisplayProgress(progress.value,searchClock.value,stopping.value))
const searchActive=computed(()=>teamDpsSearchActive(displayProgress.value))
const canStopSearch=computed(()=>searchActive.value && progress.value.feasible_teams>0)
const progressPercent=computed(()=>teamDpsProgressValue(displayProgress.value,searchClock.value))
const searchTimeText=computed(()=>{
 if(!searchActive.value)return undefined;
 if(activeSearchLevel.value?.ms===null)return `已搜索 ${duration(searchClock.value-progress.value.search_started_ms)} · 无上限`;
 const remaining=teamDpsSearchRemaining(progress.value,searchClock.value);
 return `剩余 ${duration(Math.ceil(remaining/1000)*1000)}`;
})
function openEventHit({hit,probability}:any){return openHitAnalysis(hit,probability)}
async function openHitAnalysis(hit:any,probability?:number){
 const detail={hit,probability:typeof probability==='number'?probability:undefined,enemy:selected.value.enemy??normalizeEnemy(resultContext.value.input.team_dps.enemy),character:selected.value.profiles[hit.role].character};
 activeHit.value=detail;hitBranch.value=0;showHitAnalysis.value=true;
 await nextTick();
 if(showHitAnalysis.value&&activeHit.value===detail)showHitBranch();
}
function showHitBranch(){const h=activeHit.value.hit;hitAnalysisComponent.value!.setValue(h.native?nativeAnalysis(h.native):teamDamageAnalysis(h.branches?h.branches[hitBranch.value].analysis:h.analysis,h))}
const canRestoreEquipment=computed(()=>members.value.some(member=>member.originalEquipment))
function restoreEquipment(){
 clearResults();
 for(const member of members.value){
  if(!member.originalEquipment)continue;
  member.artifactIds=member.originalEquipment.artifactIds;
  delete member.originalEquipment;
 }
}
function applyEquipment(ids:any[]){
 for(const [r,member] of members.value.entries()){
  if(sameEquipment(member.artifactIds,ids[r]))continue;
  // The snapshot belongs to this member of this task, across candidate changes and recalculations.
  member.originalEquipment ??= {artifactIds:member.artifactIds};
  member.artifactIds=ids[r]==null?ids[r]:ids[r].slice();
  if(sameEquipment(member.originalEquipment.artifactIds,ids[r]))delete member.originalEquipment;
 }
}
async function selectResult(index:number){
 selectedIndex.value=index+1;healthBranch.value=0;showResults.value=false;showHitAnalysis.value=false;activeHit.value=null;
 const manual=output.value.manual
 if(manual)output.value={...output.value,manual:undefined}
 const batch=output.value,snapshot=resultContext.value,row=batch.results[index];
 // An evaluation can have empty slots. Preserve the task's own slot list
 // and the explicit -1/null markers when there is no new build to apply.
 const fixedNative=!batch.search_stats
 const ids=fixedNative?snapshot.input.team_dps.initial_ids:row.artifacts.map(buildIds)
 if(!fixedNative||manual)applyEquipment(ids)
 detailController?.abort();detailController=null;detailBusy.value=false;
 if(row.eventTrace||row.hits)return;
 const detail=await evaluateDetail(ids,snapshot.artifacts)
 if(detail&&output.value===batch)output.value={...batch,results:batch.results.map((row:any,i:number)=>i===index?detail:row)}
}
async function evaluateDetail(ids:any[],artifacts:any[]){
 const batch=output.value,snapshot=resultContext.value
 const task=new AbortController();detailController=task;
 detailBusy.value=true;
 const input={...snapshot.input,team_dps:{...snapshot.input.team_dps,initial_ids:ids}};
 try{
  const out:any=await teamDps(input,artifacts,{mode:'evaluate',signal:task.signal});
  if(!task.signal.aborted&&output.value===batch&&resultContext.value===snapshot)return out.results[0]
 }catch(e:any){if(e.name!=='AbortError'){console.error(e);if(output.value===batch)error.value=e.message}}
 finally{if(detailController===task){detailController=null;detailBusy.value=false}}
}
async function equipPiece(role:number,slot:number,item:any){
 const batch=output.value
 const ids=equipmentIds.value.map((row:any[])=>row.slice())
 // Transfer the piece within this task only. Keep the original ranked rows intact.
 if(item){
  for(const row of ids)if(row[slot]===item.id)row[slot]=-1
 }
 ids[role][slot]=item?.id??-1
 const equipped=new Set(ids.flat())
 const pieces=(batch.manual?.pieces??[]).filter((a:any)=>a.id!==item?.id&&equipped.has(a.id))
 if(item)pieces.push(clone(item))
 const artifacts=resultContext.value.artifacts.filter((a:any)=>equipped.has(a.id)&&!pieces.some((piece:any)=>piece.id===a.id))
 const result=await evaluateDetail(ids,artifacts.concat(allArtifacts(pieces)))
 if(!result||output.value!==batch)return
 applyEquipment(ids)
 healthBranch.value=0
 showHitAnalysis.value=false
 activeHit.value=null
 output.value={...batch,manual:{ids,pieces,result}}
}
function allArtifacts(items:any[]=[...artifactStore.artifacts.value.values()]){return items.map(a=>({...convertArtifact(a),omit:a.omit}))}
async function run(mode:string){
 if(calculationState.active){showCalculationNotice('info', '当前有计算线程正在进行');return}
 const profiles = members.value.map(convertPresetToWasmInterface)
 if (mode === 'optimize') {
  for (const profile of profiles) {
   const setError = artifactSetSelectionError(profile.constraint?.set_mode)
   if (setError) return showCalculationNotice('warning', setError)
  }
  const conflicts = teamPresetConflicts(members.value, artifactStore.artifacts.value)
  if (conflicts.length) {
   const details = conflicts.map(({roles, slots}) => {
    const names = roles.map((r:number) => labels[r])
    const wearers = names.slice(0, -1).join('、') + '和' + names[names.length - 1]
    const pieces = slots.map((slot:number) => slotLabels[slot]).join('、')
    return `${wearers}的预设共用了${pieces}。`
   }).join('')
   return showCalculationNotice('warning', details + '请先调整角色预设，确保每件圣遗物只由一名角色穿戴，再重新配装。')
  }
 }
 if(!axisReady.value)return
 detailController?.abort();showHitAnalysis.value=false;activeHit.value=null;
 const level=mode==='optimize'?searchLevels[searchIntensity.value]:null;
 const input=JSON.parse(JSON.stringify({single_interfaces:profiles,team_dps:{axis:props.configuration,initial_ids:members.value.map(p=>p.artifactIds),initial_hp:initialHp.value.map(v=>v/100),enemy:enemyConfig.value,enemy_is_slime:enemyIsSlime.value,enemy_count:enemyCount.value,damage_scope:damageScope.value,narzissenkreuz_enabled:narzissenkreuzEnabled.value,weapon_conditions:weaponConditions.value,widsith_mode:widsithMode.value,frozen:frozen.value,objective:objective.value,metric:metric.value,search_algorithm:'auto',...sessionBackend(computeBackend.value),result_count:count.value,...(level?{search_duration_ms:level.ms}:{}),minimum_artifact_level:minLevel.value}}))
 const items:any[]=JSON.parse(JSON.stringify([...artifactStore.artifacts.value.values()])),artifacts=allArtifacts(items);
 const snapshot={input,artifacts,items:new Map(items.map(a=>[a.id,a]))};
 lastInput=input;activeSearchLevel.value=level;busy.value=true;error.value='';started.value=clock.value=performance.now();progress.value={phase:'initialize',evaluated_teams:0,eta_ms:null};const taskTimer=setInterval(()=>clock.value=performance.now(),100);timer=taskTimer
 backgrounded=false;showProgress.value=true
 const accountId=accountStore.currentAccountId.value,uid=loadedUid;
 const itemMap=Object.fromEntries(items.map(a=>[a.id,a]));
 const historyDetail={input,artifacts,items:itemMap,view:{fields:clone(Object.fromEntries(Object.entries(taskFields).map(([key,value])=>[key,value.value]))),axisFileName:props.axisFileName,uid},resultVersion:TEAM_DPS_RESULT_VERSION,engineRulesVersion,axis:props.configuration};
 const job=calculationHistory.start({accountId,kind:'team',label:labels.join('／'),axisFileName:props.axisFileName,members:historyMembers(input.single_interfaces,itemMap,input.single_interfaces.map(()=>[]))},historyDetail,async({signal,stopSignal,onProgress}:any)=>{
  const result:any=await teamDps(input,artifacts,{mode,signal,stopSignal,onProgress:(p:any)=>{onProgress(p);clock.value=performance.now();progress.value=p}});
  const first=result.results[0],total=first?.[input.team_dps.metric];
  return {detail:{...historyDetail,output:packResult(result)},summary:{members:historyMembers(input.single_interfaces,itemMap,first?first.artifacts.map(buildIds):input.single_interfaces.map(()=>[])),...(first?{totalDamage:total,dps:total/first.duration,axisDuration:first.duration}:{})}};
 },{stoppable:mode==='optimize'});
 const task=job.controller;controller=task
 try{
  const {detail}:any=await job.promise;recordUsage('action.team-dps');recordCharacterUsage('action.team-dps',input.single_interfaces.map((x:any)=>x.character.name));
  if(task.signal.aborted||controller!==task||backgrounded||!pageActive||accountStore.currentAccountId.value!==accountId||loadedUid!==uid)return;
  resultContext.value=snapshot;output.value=unpackTeamDpsResult(detail.output);sortMetric.value=input.team_dps.metric;
  if(output.value.results.length){
   if(output.value.search_stop_reason==='stopped')void selectResult(0);
   else await selectResult(0);
  }
 }
 catch(e:any){
  if(e.name==='AbortError'){
   if(controller===task)showCalculationNotice('info', '计算已取消')
  }else{
   console.error(e)
   if(controller===task && accountStore.currentAccountId.value===accountId && loadedUid===uid){
    clearResults()
    error.value=e.message
   }
  }
 }
 finally{clearInterval(taskTimer);if(controller===task){clock.value=performance.now();busy.value=false;showProgress.value=false;controller=null;timer=null}}
}
async function exportDebug(){
 try{
  const blob=await exportTeamDpsResult({resultVersion:TEAM_DPS_RESULT_VERSION,input:lastInput,result_input:resultContext.value?.input,result:packResult(output.value),error:error.value,usageStats:usageStatsDebugInfo(),contentPatch:patchDebugInfo()})
  const filename='team-dps-debug.json'
  if(isNative){
   recordUsageUnlessCancelled(await saveText(await blob.text(),'application/json',filename),'action.debug-export')
   return
  }
  const url=URL.createObjectURL(blob),a=document.createElement('a')
  a.href=url;a.download=filename;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000)
  recordUsage('action.debug-export')
 }catch(e:any){console.error(e);showCalculationNotice('error',e.message)}
}
for(let r=0;r<4;r++){
 watch(()=>names.value[r],()=>{if(!restoringTask&&presetStore.presets.value[names.value[r]]?.item)loadPreset(r)},{flush:'sync'});
 watch(()=>presetStore.presets.value[names.value[r]]?.item,(item:any)=>{if(item&&!restoringTask&&!taskRestored)loadPreset(r)},{deep:true,flush:'sync'});
}
watch(()=>[mys.selectedUid.value,presetStore.allFlat.value.map(p=>p.name),mys.data.value.entries],()=>{if(pageActive)autoLoad()},{immediate:true,deep:true})
watch([readTaskFields,output,resultContext],saveTask,{flush:'post'})
watch(()=>accountStore.currentAccountId.value,()=>{clearResults();names.value=['','','',''];members.value=roles.map(fresh);weaponConditions.value=roles.map(()=>defaultWeaponOptions());widsithMode.value=roles.map(()=>'average');loadedUid=null})
onBeforeUnmount(()=>{pageActive=false;backgroundCalculation();detailController?.abort();if(timer)clearInterval(timer);saveTask()})
onDeactivated(()=>{pageActive=false;weaponPickerOpen.value=false;if(busy.value)backgroundCalculation();saveTask()})
if(props.historyDetail){
 restoringTask=true;taskRestored=true;
 applyTaskFields(clone(props.historyDetail.view.fields));
 lastInput=clone(props.historyDetail.input);
 resultContext.value={input:clone(props.historyDetail.input),artifacts:clone(props.historyDetail.artifacts),items:new Map(Object.entries(clone(props.historyDetail.items)).map(([id,item])=>[Number(id),item]))};
 if(props.historyDetail.output&&canRestoreTeamDpsResult(props.historyDetail,props.configuration,engineRulesVersion))output.value=unpackTeamDpsResult(props.historyDetail.output);
 selectedIndex.value=1;restoringTask=false;
 if(output.value?.results.length)nextTick(()=>selectResult(0));
}
</script>
<style scoped>
.hit-context { display: flex; flex-wrap: wrap; align-items: center; gap: 6px 16px; margin-bottom: 10px; color: var(--cx-dim); font-size: 13px; overflow-wrap: anywhere; }
.hit-context strong { color: var(--cx-letter); }
.hit-context :deep(.select-trigger) { max-width: 100%; }
.team-dps{display:flex;flex-direction:column;gap:14px;padding:0 0 10px;font-variant-numeric:tabular-nums}
.dps-card{background:var(--cx-card);border:1px solid var(--cx-step-2);border-radius:14px;padding:18px;min-width:0;box-shadow:0 8px 24px #24395708}
.card-heading{display:flex;align-items:center;justify-content:space-between;gap:12px;margin-bottom:12px}.card-heading h3{display:flex;align-items:center;gap:10px;font-size:20px;font-weight:650;margin:0;letter-spacing:.02em}.card-heading h3 svg{color:var(--cx-gold);width:22px;height:22px}
.general-grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px 22px}.setting-field{min-width:0}.setting-field>label{display:flex;align-items:center;flex-wrap:wrap;gap:9px;color:var(--cx-dim);font-size:16px;font-weight:600;margin-bottom:7px}.setting-field :deep(.select-trigger),.setting-field .team-number{width:100%}.setting-field :deep(.ui-input){min-height:36px}.setting-field :deep(.ui-input){text-align:center;font-size:20px;font-weight:650}.setting-field .team-slider{margin-top:2px;height:22px}.role-chip{font-size:13px;color:#3d8d87;border:1px solid #b7dad6;background:#eff9f7;padding:1px 7px;border-radius:20px;font-weight:500}
.team-workspace{display:grid;grid-template-columns:minmax(0,1fr) 320px;gap:14px;align-items:start}.team-editor{display:flex;flex-direction:column;gap:14px;min-width:0}.axis-duration{color:#438e96;font-weight:650;font-size:20px}.team-roster{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:8px}.roster-member{display:flex;align-items:center;flex-direction:column;gap:5px;background:transparent;color:var(--cx-dim);border:1px solid transparent;border-radius:12px;padding:8px 4px;cursor:pointer;font:inherit;transition:background .15s,border-color .15s}.roster-member img{width:80px;height:80px;object-fit:cover;border-radius:50%;background:var(--cx-step);border:2px solid var(--cx-step-2)}.roster-member strong{font-size:17px;white-space:nowrap}.roster-member>span{font-size:14px;color:var(--cx-dim)}.roster-member:hover{background:var(--cx-step)}.roster-member.active{background:var(--cx-step);border-color:var(--cx-step-2);color:var(--cx-gold)}.roster-member.active img{border-color:var(--role-accent);box-shadow:0 0 17px color-mix(in srgb,var(--role-accent) 28%,transparent)}
.member .card-heading{margin-bottom:12px}
.member :deep(.select-trigger){width:100%}
.member :deep(.team-form-item){margin-bottom:12px}
.member-form>:last-child{margin-bottom:0}
.member-character-cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%, 390px),1fr));gap:12px;align-items:start;margin-bottom:14px}
.member-weapon{margin-bottom:14px}
.member-weapon-fields{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}
.member-weapon :deep(.detail){display:block}
.member-weapon :deep(.detail-body){padding-left:0}
.member-weapon :deep(.name){font-size:15px;color:var(--cx-letter);margin:0 0 4px}
.member-weapon :deep(.description){font-size:13px;line-height:1.65;color:var(--cx-dim);word-break:normal;overflow-wrap:anywhere}
.member-weapon-trigger[data-slot="button"]{width:64px;height:64px;padding:2px;margin-bottom:4px;border:1px dashed var(--cx-dim);border-radius:10px;background:transparent}
.member-weapon-trigger[data-slot="button"]:hover:enabled{background:var(--cx-step);border-color:var(--cx-gold)}
.member-weapon-trigger img{width:100%;height:100%;object-fit:contain}
.character-panel{position:sticky;top:12px;padding-bottom:18px}.panel-identity{display:flex;align-items:center;gap:12px;margin:12px 0}.panel-identity>img{height:76px;width:76px;object-fit:cover;border-radius:50%;background:var(--cx-step);border:2px solid #acd8d5}.panel-identity h3{margin:0 0 7px;font-size:22px}.panel-badges{display:flex;gap:6px;flex-wrap:wrap}.panel-badges span{border-radius:14px;background:var(--cx-step);border:1px solid var(--cx-step-2);padding:2px 7px;font-size:14px;color:var(--cx-dim)}.panel-stats{margin:0}.panel-stats>div{display:flex;justify-content:space-between;align-items:center;gap:12px;padding:8px 5px;border-bottom:1px solid var(--cx-step-2);font-size:16px}.panel-stats>div:nth-child(even){background:var(--cx-card)}.panel-stats dt{color:var(--cx-dim)}.panel-stats dd{margin:0;font-size:19px;font-weight:650;color:var(--cx-letter)}.panel-weapon{display:flex;align-items:center;gap:10px;margin-top:12px;font-size:16px;color:var(--cx-dim)}.panel-weapon img{width:42px;height:42px;object-fit:contain}.panel-empty{min-height:64px;display:flex;align-items:center;justify-content:center;color:var(--cx-dim);font-size:15px}
.controls{display:flex;align-items:center;gap:14px;flex-wrap:wrap}.controls label{display:flex;align-items:center;gap:8px}.optimization-fields{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:12px}.optimization-fields>label{display:flex;flex-direction:column;align-items:stretch;font-size:16px;color:var(--cx-dim);gap:7px}.optimization-fields :deep(.select-trigger),.optimization-fields .team-number{width:100%}.actions{display:flex;align-items:center;gap:12px;flex-wrap:wrap;margin-top:14px;padding-top:14px;border-top:1px solid var(--cx-step-2)}.actions>.ui-button{margin:0;height:40px;padding:0 24px}.actions>.check-label{margin-left:auto;margin-right:0}
.summary{display:flex;align-items:baseline;gap:28px;flex-wrap:wrap;margin:16px 0}.summary>div{display:flex;align-items:baseline;gap:12px}.summary span{font-size:16px;color:var(--cx-dim)}.summary strong{font-size:clamp(32px,3.4vw,44px);font-weight:700;letter-spacing:-.025em}.metric-total strong{color:#e76d76}.metric-dps strong{color:var(--cx-gold)}.metric-time strong{color:#4a9f9e}.metric-time strong small{font-size:20px;margin-left:3px}.result-toolbar{display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap}.metric-switch{display:flex;padding:4px;gap:3px;border:1px solid var(--cx-step-2);border-radius:24px;background:var(--cx-step)}.metric-switch button{padding:8px 14px;border:0;background:transparent;color:var(--cx-dim);border-radius:20px;font-size:16px;cursor:pointer}.metric-switch button.active{background:var(--cx-step);color:var(--cx-gold);font-weight:650}.selection{display:flex;align-items:center;gap:10px;color:var(--cx-dim);font-size:15px}.selection .team-number{width:130px}.result-meta{display:flex;gap:16px;flex-wrap:wrap;color:var(--cx-dim);font-size:14px;margin:12px 0}
.contribution-row{display:grid;grid-template-columns:140px minmax(0,1fr) minmax(200px,25%);align-items:center;gap:16px;border-top:1px solid var(--cx-step-2);padding:12px 0}.contribution-person{display:flex;align-items:center;gap:8px;background:transparent;border:0;padding:0;color:var(--cx-dim);font:inherit;font-size:16px;cursor:pointer}.contribution-person img{height:44px;width:44px;border:1px solid var(--cx-step-2);border-radius:50%;background:var(--cx-step)}.contribution-damage{display:flex;flex-direction:column;gap:6px}.contribution-track{height:11px;border-radius:8px;background:var(--cx-step);overflow:hidden}.contribution-track>span{display:block;height:100%;border-radius:8px}.contribution-damage strong{font-size:20px;color:var(--cx-letter);font-weight:650}.contribution-damage small{font-size:14px;color:var(--cx-dim);font-weight:400}.contribution-equipment{display:flex;flex-direction:column;gap:3px;font-size:14px;line-height:1.45;color:var(--cx-dim)}.contribution-equipment>span:last-child{color:var(--cx-dim)}
.result-member{margin:14px 0 0;padding-top:14px;border-top:1px solid var(--cx-step-2)}.result-member h3{display:flex;align-items:baseline;gap:12px;flex-wrap:wrap;margin:0 0 8px;font-size:19px}.damage{font-size:14px;font-weight:400;color:var(--cx-dim)}.build-panel{display:flex;gap:14px;flex-wrap:wrap;margin:8px 0 10px;color:var(--cx-gold);font-size:15px}.gear{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(280px,100%),1fr));gap:8px}.detail-card{padding:2px 18px}.detail-table-scroll{max-height:500px}.hit-table{min-width:580px}.health-table{min-width:1315px;table-layout:fixed}.team-table-link{border-color:transparent;background:transparent;color:var(--cx-gold)}.health-values{display:block;white-space:nowrap}.health-ratio{color:var(--cx-dim);display:block;margin-top:4px;font-size:14px}.member-settings :deep(.select-trigger){width:100%}
.roster-member:focus-visible,.metric-switch button:focus-visible{outline:2px solid var(--cx-gold);outline-offset:3px}
@media(max-width:1200px){.team-workspace{grid-template-columns:minmax(0,1fr) 300px}.dps-card{padding:16px}.optimization-fields{grid-template-columns:repeat(3,minmax(0,1fr))}.roster-member img{width:68px;height:68px}.roster-member strong{font-size:16px}.contribution-row{grid-template-columns:130px minmax(0,1fr) 200px}}
@media(max-width:850px){.team-workspace{grid-template-columns:1fr}.character-panel{position:static}.panel-stats{display:grid;grid-template-columns:1fr 1fr;column-gap:20px}.general-grid{grid-template-columns:repeat(2,minmax(0,1fr))}.panel-empty{min-height:40px}.panel-identity{margin:10px 0}.roster-member img{width:76px;height:76px}.contribution-row{grid-template-columns:130px minmax(0,1fr)}.contribution-equipment{grid-column:2}.summary{gap:20px}}
@media(max-width:550px){.member-character-cards :deep(.edit-talents){min-height:40px}.team-dps{gap:10px}.dps-card{padding:14px;border-radius:12px}.general-grid{gap:12px}.setting-field>label{font-size:14px}.role-chip{font-size:12px;padding:1px 5px}.roster-member{padding:7px 2px}.roster-member img{width:56px;height:56px}.roster-member strong{font-size:14px}.team-roster{gap:4px}.optimization-fields{grid-template-columns:repeat(2,minmax(0,1fr))}.actions>.ui-button{padding:0 13px}.actions>.check-label{margin-left:0}.panel-stats{grid-template-columns:1fr}.card-heading h3{font-size:18px}.metric-switch button{padding:7px 10px;font-size:14px}.contribution-row{grid-template-columns:108px minmax(0,1fr);gap:10px}.contribution-person{gap:6px;font-size:14px}.contribution-person img{width:34px;height:34px}.contribution-damage strong{font-size:17px}.summary strong{font-size:30px}.summary{gap:14px}}

.team-constraint-fields{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px 18px}
.team-set-field{grid-column:1/-1;--set-mode-size:14px}
.member-form > .team-form-item{margin-bottom:12px}
.enemy-extra-controls :deep(.select-trigger){width:148px}
.actions > .check-label{margin-left:auto}
@media(max-width:550px){.team-constraint-fields{grid-template-columns:1fr}.actions > .check-label{margin-left:0}}
.optimization-fields { align-items: start; }
.optimization-intensity { grid-column: span 3; max-width: 740px; }
.search-progress-heading { display:flex; justify-content:space-between; align-items:baseline; gap:8px 16px; flex-wrap:wrap; margin-bottom:10px; color:var(--cx-dim); font-size:13px; }
.search-progress-heading p { display:flex; align-items:baseline; gap:7px; margin:0; color:var(--cx-letter); font-weight:600; }
.search-progress-heading p span { flex:0 0 6px; width:6px; height:6px; align-self:center; border-radius:50%; background:var(--cx-gold); }
.search-progress-heading strong { color:var(--cx-gold); }
.search-progress-metrics { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:10px; margin:16px 0 12px; font-variant-numeric:tabular-nums; }
.search-progress-metrics div { min-width:0; padding:12px; border:1px solid var(--cx-step-2); border-radius:10px; background:var(--cx-step); }
.search-progress-metrics dt { color:var(--cx-dim); font-size:13px; }
.search-progress-metrics dd { margin:5px 0 0; color:var(--cx-letter); font-size:clamp(20px,5vw,27px); font-weight:700; line-height:1.2; overflow-wrap:anywhere; }
.search-progress-metrics div:first-child dd { color:var(--cx-gold); }
.search-progress-metrics small { color:var(--cx-dim); font-size:13px; }
.search-progress-details { display:flex; flex-wrap:wrap; gap:4px 14px; color:var(--cx-dim); font-size:13px; font-variant-numeric:tabular-nums; }
.search-progress-actions { display:flex; flex-wrap:wrap; justify-content:flex-end; width:100%; gap:8px; }
.search-progress-actions > :first-child { margin-right:auto; }
@media(min-width:960px) { .optimization-fields { grid-template-columns:repeat(5,minmax(0,1fr)); } }
@media(max-width:959px) { .optimization-intensity { grid-column:1 / -1; } }
@media(max-width:639px) { .optimization-fields { grid-template-columns:minmax(0,1fr); } }
</style>
