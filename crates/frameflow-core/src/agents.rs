//! Declarative agent-team blueprints and run records.
//!
//! The orchestration model takes its cues from OCCA's agents / tasks /
//! handoffs layout: a team is *data* (agents, tasks and their dependencies)
//! instead of hard-coded control flow, one leader agent dispatches work to
//! specialist sub-agents, and every task maps to a real capability from a
//! fixed catalog. Human review and publishing are human-only gates that an
//! agent can never execute on the operator's behalf.
//!
//! Runs are persisted for observability and replay: each step records its
//! attempts and result, and each event keeps the hand-off trail.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const DEFAULT_TEAM_ID: &str = "standard";
pub const AGENT_MAX: usize = 12;
pub const TASK_MAX: usize = 24;

/// One capability an agent task can invoke. The catalog is fixed by the
/// product: a blueprint can compose these actions but can never invent new
/// tools, and human gates can never be downgraded to automatic steps.
#[derive(Debug, Clone, Serialize)]
pub struct AgentActionInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    /// `local` (no provider call), `paid` (may call a configured model or
    /// voice provider and bill), or `human` (operator-only gate).
    pub cost: &'static str,
    pub human_gate: bool,
}

pub const ACTIONS: &[AgentActionInfo] = &[
    AgentActionInfo {
        id: "generate_script",
        label: "生成脚本",
        description: "按主题、账号定位与知识库生成结构化脚本；未启用在线模型时使用内置提纲，不发起网络请求。",
        cost: "paid",
        human_gate: false,
    },
    AgentActionInfo {
        id: "prepare_assets",
        label: "匹配配图",
        description: "按分镜文案匹配本项目可用素材；只自动绑定带「允许托管使用」标签的图片，其余仅给出建议。",
        cost: "local",
        human_gate: false,
    },
    AgentActionInfo {
        id: "synthesize_voice",
        label: "合成配音",
        description: "按当前旁白合成配音并生成时间轴；缓存指纹一致时直接复用，不重复计费。",
        cost: "paid",
        human_gate: false,
    },
    AgentActionInfo {
        id: "render_video",
        label: "渲染成片与质检",
        description: "渲染画面与封面、生成字幕，执行技术质检并生成交付包；已有有效缓存时复用。",
        cost: "local",
        human_gate: false,
    },
    AgentActionInfo {
        id: "ai_review",
        label: "AI 预审",
        description: "对当前成片做内容合规预审，输出风险等级与修改建议；失败不会伪造通过。",
        cost: "paid",
        human_gate: false,
    },
    AgentActionInfo {
        id: "human_review",
        label: "人工审核",
        description: "必须由你在桌面端看片后通过或退回；Agent 不会替你决定。",
        cost: "human",
        human_gate: true,
    },
    AgentActionInfo {
        id: "publish",
        label: "发布",
        description: "必须由你选择账号与可见范围，并在项目中逐条确认提交；Agent 不会自动发布。",
        cost: "human",
        human_gate: true,
    },
];

pub fn action(id: &str) -> Option<&'static AgentActionInfo> {
    ACTIONS.iter().find(|action| action.id == id)
}

/// One agent in a team. Exactly one agent has `role = "leader"`; every other
/// agent has `reports_to` pointing at the leader or another specialist,
/// forming a tree.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub duty: String,
    #[serde(default)]
    pub instructions: String,
    /// `leader` or `specialist`.
    #[serde(default = "default_specialist")]
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports_to: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_specialist() -> String {
    "specialist".into()
}

fn default_true() -> bool {
    true
}

/// One task in a team. `action` must exist in [`ACTIONS`] and `agent` must be
/// an enabled member of the team. Tasks form a DAG through `depends_on`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentTaskSpec {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    pub agent: String,
    pub action: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// `auto` runs automatically, `confirm` pauses until the operator confirms
    /// this step, `human` is an operator-only gate (never executed by agents).
    #[serde(default = "default_auto")]
    pub mode: String,
    /// A failed optional task is skipped instead of stopping the run.
    #[serde(default)]
    pub optional: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_auto() -> String {
    "auto".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgentTeam {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// `hierarchical` (leader + reporting tree) or `sequential`.
    #[serde(default = "default_pattern")]
    pub pattern: String,
    pub agents: Vec<AgentSpec>,
    pub tasks: Vec<AgentTaskSpec>,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub updated_at: String,
}

fn default_pattern() -> String {
    "hierarchical".into()
}

/// One step inside a persisted run. `status` is one of `pending`, `ready`,
/// `running`, `done`, `failed` or `skipped`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct TeamRunStep {
    pub id: String,
    pub label: String,
    pub description: String,
    pub agent: String,
    pub agent_name: String,
    pub action: String,
    pub mode: String,
    pub optional: bool,
    pub depends_on: Vec<String>,
    pub status: String,
    pub attempts: u32,
    pub summary: String,
    pub error: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

/// One line in the run log (plan, dispatch, result, handoff, gate, error...).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct TeamRunEvent {
    pub at: String,
    pub kind: String,
    pub agent: Option<String>,
    pub agent_name: Option<String>,
    pub step: Option<String>,
    pub message: String,
}

/// Persisted orchestration run. `status` is one of `running`, `ready`,
/// `waiting_human`, `waiting_confirm`, `completed`, `failed`, `cancelled`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct TeamRun {
    pub id: String,
    pub team_id: String,
    pub team_name: String,
    /// `step` or `auto`.
    pub mode: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
    pub summary: String,
    pub error: String,
    /// Content revision snapshot when the run was created (informational).
    pub revision: String,
    pub steps: Vec<TeamRunStep>,
    pub events: Vec<TeamRunEvent>,
}

/// Trim user-editable strings before validation and persistence.
pub fn trim_team(team: &mut AgentTeam) {
    team.id = team.id.trim().to_ascii_lowercase();
    team.name = team.name.trim().to_string();
    team.description = team.description.trim().to_string();
    team.pattern = team.pattern.trim().to_ascii_lowercase();
    for agent in &mut team.agents {
        agent.id = agent.id.trim().to_ascii_lowercase();
        agent.name = agent.name.trim().to_string();
        agent.duty = agent.duty.trim().to_string();
        agent.instructions = agent.instructions.trim().to_string();
        agent.role = agent.role.trim().to_ascii_lowercase();
        agent.reports_to = agent
            .reports_to
            .take()
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty());
    }
    for task in &mut team.tasks {
        task.id = task.id.trim().to_ascii_lowercase();
        task.label = task.label.trim().to_string();
        task.description = task.description.trim().to_string();
        task.agent = task.agent.trim().to_ascii_lowercase();
        task.action = task.action.trim().to_ascii_lowercase();
        task.mode = task.mode.trim().to_ascii_lowercase();
        task.depends_on = task
            .depends_on
            .drain(..)
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty())
            .collect();
    }
}

fn valid_id(id: &str, max: usize) -> bool {
    !id.is_empty()
        && id.chars().count() <= max
        && id
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Validate a team blueprint. Error messages are user-facing Chinese copy.
pub fn validate_team(team: &AgentTeam) -> Result<(), String> {
    if !valid_id(&team.id, 40) {
        return Err("团队 ID 只能包含小写字母、数字、-、_，且不超过 40 个字符。".into());
    }
    let name_len = team.name.chars().count();
    if name_len == 0 || name_len > 40 {
        return Err("团队名称需为 1–40 个字符。".into());
    }
    if team.description.chars().count() > 300 {
        return Err("团队说明最多 300 个字符。".into());
    }
    if !matches!(team.pattern.as_str(), "hierarchical" | "sequential") {
        return Err("协作模式只能是 hierarchical（主子层级）或 sequential（顺序执行）。".into());
    }
    if team.agents.is_empty() {
        return Err("团队至少需要 1 个 Agent。".into());
    }
    if team.agents.len() > AGENT_MAX {
        return Err(format!("团队成员最多 {AGENT_MAX} 个。"));
    }
    let mut agents: HashMap<&str, &AgentSpec> = HashMap::new();
    for agent in &team.agents {
        if !valid_id(&agent.id, 32) {
            return Err(format!(
                "Agent ID「{}」格式不正确（小写字母、数字、-、_，最多 32 个字符）。",
                agent.id
            ));
        }
        if agents.insert(agent.id.as_str(), agent).is_some() {
            return Err(format!("Agent ID 重复：{}。", agent.id));
        }
        let len = agent.name.chars().count();
        if len == 0 || len > 24 {
            return Err(format!("Agent「{}」的名称需为 1–24 个字符。", agent.id));
        }
        if agent.duty.chars().count() > 80 {
            return Err(format!("Agent「{}」的职责最多 80 个字符。", agent.name));
        }
        if agent.instructions.chars().count() > 2000 {
            return Err(format!("Agent「{}」的指令最多 2000 个字符。", agent.name));
        }
        if !matches!(agent.role.as_str(), "leader" | "specialist") {
            return Err(format!(
                "Agent「{}」的角色只能是 leader（主 Agent）或 specialist（子 Agent）。",
                agent.name
            ));
        }
    }
    let leaders: Vec<&AgentSpec> = team.agents.iter().filter(|a| a.role == "leader").collect();
    if leaders.len() != 1 {
        return Err("每个团队必须有且只有 1 个主 Agent（leader）。".into());
    }
    let leader = leaders[0];
    if !leader.enabled {
        return Err("主 Agent 不能停用。".into());
    }
    if leader
        .reports_to
        .as_deref()
        .is_some_and(|reports| !reports.is_empty())
    {
        return Err("主 Agent 不需要汇报给其他 Agent。".into());
    }
    for agent in &team.agents {
        if agent.role == "leader" {
            continue;
        }
        let Some(reports) = agent.reports_to.as_deref().filter(|r| !r.is_empty()) else {
            return Err(format!("子 Agent「{}」需要选择汇报对象。", agent.name));
        };
        if reports == agent.id {
            return Err(format!("Agent「{}」不能汇报给自己。", agent.name));
        }
        if !agents.contains_key(reports) {
            return Err(format!(
                "Agent「{}」的汇报对象不存在：{}。",
                agent.name, reports
            ));
        }
        let mut seen: HashSet<&str> = HashSet::new();
        let mut current = reports;
        loop {
            if current == leader.id.as_str() {
                break;
            }
            if !seen.insert(current) {
                return Err(format!("Agent 汇报关系存在循环：{}。", agent.name));
            }
            match agents
                .get(current)
                .and_then(|item| item.reports_to.as_deref())
                .filter(|next| !next.is_empty())
            {
                Some(next) => current = next,
                None => {
                    return Err(format!(
                        "Agent「{}」的汇报关系没有指向主 Agent「{}」。",
                        agent.name, leader.name
                    ))
                }
            }
        }
    }
    if team.tasks.is_empty() {
        return Err("团队至少需要 1 个任务。".into());
    }
    if team.tasks.len() > TASK_MAX {
        return Err(format!("任务最多 {TASK_MAX} 个。"));
    }
    let mut tasks: HashMap<&str, &AgentTaskSpec> = HashMap::new();
    for task in &team.tasks {
        if !valid_id(&task.id, 32) {
            return Err(format!(
                "任务 ID「{}」格式不正确（小写字母、数字、-、_，最多 32 个字符）。",
                task.id
            ));
        }
        if tasks.insert(task.id.as_str(), task).is_some() {
            return Err(format!("任务 ID 重复：{}。", task.id));
        }
        let len = task.label.chars().count();
        if len == 0 || len > 24 {
            return Err(format!("任务「{}」的名称需为 1–24 个字符。", task.id));
        }
        if task.description.chars().count() > 200 {
            return Err(format!("任务「{}」的说明最多 200 个字符。", task.label));
        }
        let Some(agent) = agents.get(task.agent.as_str()) else {
            return Err(format!(
                "任务「{}」指定的 Agent 不存在：{}。",
                task.label, task.agent
            ));
        };
        if !agent.enabled {
            return Err(format!(
                "任务「{}」指定的 Agent「{}」已停用。",
                task.label, agent.name
            ));
        }
        let Some(info) = action(&task.action) else {
            return Err(format!("任务「{}」使用了未知动作：{}。", task.label, task.action));
        };
        if !matches!(task.mode.as_str(), "auto" | "confirm" | "human") {
            return Err(format!(
                "任务「{}」的执行方式只能是 auto、confirm 或 human。",
                task.label
            ));
        }
        if info.human_gate && task.mode != "human" {
            return Err(format!(
                "人工关口「{}」只能由你亲自完成，不能交给 Agent 自动执行。",
                task.label
            ));
        }
        if !info.human_gate && task.mode == "human" {
            return Err(format!(
                "任务「{}」不是人工关口，不能设为人工方式。",
                task.label
            ));
        }
    }
    for task in &team.tasks {
        let mut seen: HashSet<&str> = HashSet::new();
        for dep in &task.depends_on {
            if dep == &task.id {
                return Err(format!("任务「{}」不能依赖自己。", task.label));
            }
            if !seen.insert(dep.as_str()) {
                return Err(format!("任务「{}」重复依赖同一任务：{}。", task.label, dep));
            }
            let Some(dep_task) = tasks.get(dep.as_str()) else {
                return Err(format!(
                    "任务「{}」依赖的任务不存在：{}。",
                    task.label, dep
                ));
            };
            if task.enabled && !dep_task.enabled {
                return Err(format!(
                    "启用的任务「{}」不能依赖已停用的任务「{}」。",
                    task.label, dep_task.label
                ));
            }
        }
    }
    fn visit<'a>(
        id: &'a str,
        tasks: &HashMap<&'a str, &'a AgentTaskSpec>,
        visiting: &mut HashSet<&'a str>,
        done: &mut HashSet<&'a str>,
    ) -> Result<(), String> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id) {
            let label = tasks.get(id).map(|task| task.label.as_str()).unwrap_or(id);
            return Err(format!("任务依赖存在循环：{label}。"));
        }
        if let Some(task) = tasks.get(id) {
            for dep in &task.depends_on {
                visit(dep.as_str(), tasks, visiting, done)?;
            }
        }
        visiting.remove(id);
        done.insert(id);
        Ok(())
    }
    let mut visiting = HashSet::new();
    let mut done = HashSet::new();
    for task in &team.tasks {
        visit(task.id.as_str(), &tasks, &mut visiting, &mut done)?;
    }
    if !team.tasks.iter().any(|task| task.enabled) {
        return Err("至少需要启用 1 个任务。".into());
    }
    Ok(())
}

pub fn leader(team: &AgentTeam) -> Option<&AgentSpec> {
    team.agents.iter().find(|agent| agent.role == "leader")
}

fn agent(
    id: &str,
    name: &str,
    duty: &str,
    role: &str,
    reports_to: Option<&str>,
    instructions: &str,
) -> AgentSpec {
    AgentSpec {
        id: id.into(),
        name: name.into(),
        duty: duty.into(),
        instructions: instructions.into(),
        role: role.into(),
        reports_to: reports_to.map(str::to_string),
        enabled: true,
    }
}

fn task(
    id: &str,
    label: &str,
    description: &str,
    agent: &str,
    action: &str,
    depends_on: &[&str],
    mode: &str,
    optional: bool,
) -> AgentTaskSpec {
    AgentTaskSpec {
        id: id.into(),
        label: label.into(),
        description: description.into(),
        agent: agent.into(),
        action: action.into(),
        depends_on: depends_on.iter().map(|dep| (*dep).into()).collect(),
        mode: mode.into(),
        optional,
        enabled: true,
    }
}

fn standard_gate_tasks(human_agent: &str, publish_agent: &str) -> Vec<AgentTaskSpec> {
    vec![
        task(
            "human_review",
            "人工审核",
            "你亲自看片并决定通过或退回；Agent 不会代你通过。",
            human_agent,
            "human_review",
            &["review"],
            "human",
            false,
        ),
        task(
            "publish",
            "发布",
            "你选择账号与可见范围，预览后逐条确认提交；Agent 不会自动发布。",
            publish_agent,
            "publish",
            &["human_review"],
            "human",
            false,
        ),
    ]
}

/// Built-in team presets. `standard` keeps the original six-role crew so old
/// projects gain the richer orchestration view without any migration.
pub fn builtin_teams() -> Vec<AgentTeam> {
    vec![standard_team(), lean_team(), deep_team()]
}

pub fn builtin_team(id: &str) -> Option<AgentTeam> {
    builtin_teams().into_iter().find(|team| team.id == id)
}

fn standard_team() -> AgentTeam {
    let mut tasks = vec![
        task(
            "script",
            "写脚本",
            "按主题、账号定位与知识库生成结构化脚本。",
            "writer",
            "generate_script",
            &[],
            "auto",
            false,
        ),
        task(
            "assets",
            "匹配配图",
            "匹配可用素材，只自动绑定带「允许托管使用」标签的图片。",
            "art",
            "prepare_assets",
            &["script"],
            "auto",
            false,
        ),
        task(
            "voice",
            "合成配音",
            "按当前旁白合成配音并生成时间轴；缓存一致时复用。",
            "voice",
            "synthesize_voice",
            &["script", "assets"],
            "auto",
            false,
        ),
        task(
            "render",
            "渲染与质检",
            "渲染画面与封面、生成字幕，完成技术质检与交付包。",
            "qa",
            "render_video",
            &["voice"],
            "auto",
            false,
        ),
        task(
            "review",
            "AI 预审",
            "检查内容合规与风险，给出修改建议。",
            "reviewer",
            "ai_review",
            &["render"],
            "auto",
            false,
        ),
    ];
    tasks.extend(standard_gate_tasks("reviewer", "director"));
    AgentTeam {
        id: DEFAULT_TEAM_ID.into(),
        name: "标准创作组".into(),
        description: "6 个角色分工协作：主 Agent 编排，脚本、素材、配音、成片质检与审核各司其职；人工审核和发布始终由你把关。"
            .into(),
        pattern: "hierarchical".into(),
        agents: vec![
            agent(
                "director",
                "流程主管",
                "决定下一步，分派任务，检查交付并记录交接",
                "leader",
                None,
                "你是主 Agent：根据任务清单把工作分派给最合适的子 Agent，检查每一步的真实产物，再决定下一步。人工审核和发布必须交回给操作者，不得代替操作者通过或发布。",
            ),
            agent(
                "writer",
                "脚本分镜",
                "写标题、文案和每一幕的画面",
                "specialist",
                Some("director"),
                "根据项目主题、账号定位与知识库撰写结构化脚本；只引用项目范围内可用的素材与知识，不要编造来源。",
            ),
            agent(
                "art",
                "素材管理",
                "按分镜匹配本项目可用素材；只自动绑定「允许托管使用」的图片",
                "specialist",
                Some("director"),
                "根据场景文案与素材标签匹配图片；没有把握时只给建议，不擅自绑定未授权素材。",
            ),
            agent(
                "voice",
                "配音",
                "按镜头生成旁白和时间轴",
                "specialist",
                Some("director"),
                "按当前脚本旁白合成配音；旁白没有变化时优先复用缓存，避免重复计费。",
            ),
            agent(
                "qa",
                "成片质检",
                "渲染画面与字幕，检查时长、画面和声音，生成交付包",
                "specialist",
                Some("director"),
                "渲染成片、封面与字幕，执行技术质检；质检未通过时如实报告问题，不伪造通过。",
            ),
            agent(
                "reviewer",
                "审核员",
                "内容合规预审，交给人做最终决定",
                "specialist",
                Some("director"),
                "对成片做文本层面的内容合规预审，指出风险与修改建议；预审失败时明确报告未完成，绝不伪造通过。最终决定由操作者做出。",
            ),
        ],
        tasks,
        builtin: true,
        updated_at: String::new(),
    }
}

fn lean_team() -> AgentTeam {
    let mut tasks = vec![
        task(
            "script",
            "写脚本",
            "按主题与账号定位生成结构化脚本。",
            "writer",
            "generate_script",
            &[],
            "auto",
            false,
        ),
        task(
            "assets",
            "匹配配图",
            "匹配可用素材，只自动绑定「允许托管使用」的图片。",
            "producer",
            "prepare_assets",
            &["script"],
            "auto",
            true,
        ),
        task(
            "voice",
            "合成配音",
            "按旁白合成配音并生成时间轴。",
            "producer",
            "synthesize_voice",
            &["script", "assets"],
            "auto",
            false,
        ),
        task(
            "render",
            "渲染与质检",
            "渲染成片、封面与字幕，完成技术质检与交付包。",
            "producer",
            "render_video",
            &["voice"],
            "auto",
            false,
        ),
        task(
            "review",
            "AI 预审",
            "完成内容合规预审。",
            "producer",
            "ai_review",
            &["render"],
            "auto",
            false,
        ),
    ];
    tasks.extend(standard_gate_tasks("director", "director"));
    AgentTeam {
        id: "lean".into(),
        name: "精简创作组".into(),
        description: "3 个角色快速出片：编剧写稿，制作员完成配音、画面与预审；人工审核和发布仍由你把关。"
            .into(),
        pattern: "sequential".into(),
        agents: vec![
            agent(
                "director",
                "流程主管",
                "编排任务，检查交付，交回人工审核与发布",
                "leader",
                None,
                "你是主 Agent：按任务清单派活并检查结果；人工审核和发布必须由操作者亲自完成。",
            ),
            agent(
                "writer",
                "编剧",
                "写标题、文案和每一幕的画面",
                "specialist",
                Some("director"),
                "根据主题与账号定位撰写结构化脚本，只使用项目范围内可用的素材与知识。",
            ),
            agent(
                "producer",
                "制作员",
                "配音、配图、成片渲染、质检与 AI 预审",
                "specialist",
                Some("director"),
                "按顺序完成配图、配音、渲染、质检与预审；每一步都基于真实产物，不伪造结果。",
            ),
        ],
        tasks,
        builtin: true,
        updated_at: String::new(),
    }
}

fn deep_team() -> AgentTeam {
    let mut tasks = vec![
        task(
            "script",
            "写脚本",
            "按主题、账号定位与知识库生成结构化脚本。",
            "writer",
            "generate_script",
            &[],
            "auto",
            false,
        ),
        task(
            "assets",
            "匹配配图",
            "匹配可用素材，只自动绑定「允许托管使用」的图片。",
            "art",
            "prepare_assets",
            &["script"],
            "auto",
            false,
        ),
        task(
            "voice",
            "合成配音",
            "按当前旁白合成配音并生成时间轴。",
            "voice",
            "synthesize_voice",
            &["script", "assets"],
            "auto",
            false,
        ),
        task(
            "render",
            "渲染与剪辑",
            "渲染画面、封面与字幕，生成交付包并做技术质检。",
            "editor",
            "render_video",
            &["voice"],
            "auto",
            false,
        ),
        task(
            "review",
            "AI 预审",
            "复核内容合规与风险，给出修改建议。",
            "reviewer",
            "ai_review",
            &["render"],
            "auto",
            false,
        ),
    ];
    tasks.extend(standard_gate_tasks("reviewer", "director"));
    AgentTeam {
        id: "deep".into(),
        name: "深度创作组".into(),
        description: "按小组分层：素材归编剧、配音归剪辑，每组由子 Agent 负责，再统一汇报给主 Agent。"
            .into(),
        pattern: "hierarchical".into(),
        agents: vec![
            agent(
                "director",
                "总编导",
                "拆解目标、分派任务、检查交付并记录交接",
                "leader",
                None,
                "你是主 Agent：把创作任务分派给编导、剪辑与审核三个方向，检查真实产物后再推进。人工审核和发布必须交回操作者。",
            ),
            agent(
                "writer",
                "编剧组长",
                "负责脚本质量，并统筹画面素材建议",
                "specialist",
                Some("director"),
                "撰写结构化脚本；画面素材先由你判断需要什么，再交给素材管理执行。",
            ),
            agent(
                "art",
                "素材管理",
                "按分镜匹配本项目可用素材，给出素材建议",
                "specialist",
                Some("writer"),
                "按场景文案匹配图片；只自动绑定带「允许托管使用」的素材，其余仅给出建议。",
            ),
            agent(
                "editor",
                "剪辑组长",
                "负责配音与成片，把声音和画面合成交付",
                "specialist",
                Some("director"),
                "统筹配音合成与成片渲染，确保时间轴、画面与质检结果一致。",
            ),
            agent(
                "voice",
                "配音",
                "按镜头生成旁白和时间轴",
                "specialist",
                Some("editor"),
                "按当前脚本旁白合成配音并生成时间轴；缓存一致时复用。",
            ),
            agent(
                "reviewer",
                "审核员",
                "内容合规预审，交给人做最终决定",
                "specialist",
                Some("director"),
                "对成片做内容合规预审并给出建议；最终通过或退回由操作者决定。",
            ),
        ],
        tasks,
        builtin: true,
        updated_at: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_builtin_team_is_valid_and_keeps_human_gates() {
        for team in builtin_teams() {
            validate_team(&team).unwrap_or_else(|err| panic!("{}: {err}", team.id));
            let gates: Vec<&AgentTaskSpec> = team
                .tasks
                .iter()
                .filter(|task| action(&task.action).is_some_and(|info| info.human_gate))
                .collect();
            assert_eq!(gates.len(), 2, "{} must keep both human gates", team.id);
            assert!(gates.iter().all(|task| task.mode == "human"));
        }
    }

    #[test]
    fn validation_rejects_cycles_and_downgraded_human_gates() {
        let mut team = builtin_team(DEFAULT_TEAM_ID).unwrap();
        let review = team
            .tasks
            .iter_mut()
            .find(|task| task.id == "human_review")
            .unwrap();
        review.mode = "auto".into();
        assert!(validate_team(&team).unwrap_err().contains("人工关口"));

        let mut team = builtin_team(DEFAULT_TEAM_ID).unwrap();
        let script = team.tasks.iter_mut().find(|task| task.id == "script").unwrap();
        script.depends_on = vec!["review".into()];
        assert!(validate_team(&team).unwrap_err().contains("循环"));

        let mut team = builtin_team(DEFAULT_TEAM_ID).unwrap();
        team.agents[0].role = "specialist".into();
        assert!(validate_team(&team).unwrap_err().contains("主 Agent"));
    }
}
