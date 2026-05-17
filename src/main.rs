#![allow(non_snake_case)]
use dioxus::desktop::{Config, WindowBuilder};
use dioxus::prelude::*;

mod db;
use db::Task;

const MAIN_CSS: Asset = asset!("/assets/main.css");
const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

// 💡 컬럼 컴포넌트로 데이터를 안전하게 넘기기 위한 전용 구조체
#[derive(Clone, Debug)]
pub struct MoveTaskPayload {
    pub id: String,
    pub current_status: String,
}

fn main() {
    // Dioxus v0.5 스펙에 맞는 데스크탑 창 초기화 설정
    let window = WindowBuilder::new()
        .with_title("📦 데스크탑 로컬 칸반 보드")
        .with_inner_size(dioxus::desktop::tao::dpi::LogicalSize::new(1024.0, 768.0));

    let config = Config::new().with_window(window);

    // LaunchBuilder 패턴으로 앱 실행
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
}

fn App() -> Element {
    let mut db_pool = use_signal(|| None::<sqlx::SqlitePool>);
    let mut tasks = use_signal(Vec::<Task>::new);
    let mut new_task_title = use_signal(String::new);

    // 앱 켜질 때 DB 초기 설정 및 데이터 로드
    use_effect(move || {
        spawn(async move {
            if let Ok(pool) = db::init_db().await {
                db_pool.set(Some(pool.clone()));
                if let Ok(fetched_tasks) = sqlx::query_as::<_, Task>("SELECT * FROM tasks")
                    .fetch_all(&pool)
                    .await
                {
                    tasks.set(fetched_tasks);
                }
            }
        });
    });

    // 태스크 단계 이동 로직 (TODO -> DOING -> DONE)
    let move_task = move |payload: MoveTaskPayload| {
        let pool = db_pool.read().clone();
        if let Some(p) = pool {
            spawn(async move {
                let next_status = match payload.current_status.as_str() {
                    "TODO" => "DOING",
                    "DOING" => "DONE",
                    _ => "TODO",
                };

                let _ = sqlx::query("UPDATE tasks SET status = ? WHERE id = ?")
                    .bind(next_status)
                    .bind(&payload.id)
                    .execute(&p)
                    .await;

                if let Ok(fetched_tasks) = sqlx::query_as::<_, Task>("SELECT * FROM tasks")
                    .fetch_all(&p)
                    .await
                {
                    tasks.set(fetched_tasks);
                }
            });
        }
    };

    // 태스크 삭제 로직
    let delete_task = move |id: String| {
        let pool = db_pool.read().clone();
        if let Some(p) = pool {
            spawn(async move {
                let _ = sqlx::query("DELETE FROM tasks WHERE id = ?")
                    .bind(&id)
                    .execute(&p)
                    .await;

                if let Ok(fetched_tasks) = sqlx::query_as::<_, Task>("SELECT * FROM tasks")
                    .fetch_all(&p)
                    .await
                {
                    tasks.set(fetched_tasks);
                }
            });
        }
    };

    // 💡 버튼 클릭과 엔터키 입력에서 공통으로 호출할 '추가 비즈니스 로직'
    let perform_add_task = move || {
        let title = new_task_title.read().clone();
        if title.trim().is_empty() {
            return;
        }

        if let Some(pool) = db_pool.read().clone() {
            spawn(async move {
                let new_id = uuid::Uuid::new_v4().to_string();
                let new_item = Task {
                    id: new_id.clone(),
                    title,
                    status: "TODO".to_string(),
                };

                let _ = sqlx::query("INSERT INTO tasks (id, title, status) VALUES (?, ?, ?)")
                    .bind(&new_item.id)
                    .bind(&new_item.title)
                    .bind(&new_item.status)
                    .execute(&pool)
                    .await;

                tasks.with_mut(|vec| vec.push(new_item));
                new_task_title.set(String::new());
            });
        }
    };

    // 추가 버튼용 마우스 이벤트 래퍼 핸들러
    let on_button_click = move |_: MouseEvent| {
        perform_add_task();
    };

    rsx! {
        document::Link { rel: "stylesheet", href: MAIN_CSS } document::Link { rel: "stylesheet", href: TAILWIND_CSS }
        div { class: "min-h-screen bg-slate-900 text-slate-100 font-sans antialiased pb-12",

            // 고급스러운 블러처리 상단 헤더
            header { class: "sticky top-0 z-10 backdrop-blur-md bg-slate-900/80 border-b border-slate-800 px-6 py-4 flex items-center justify-between mb-8",
                div { class: "flex items-center space-x-3",
                    span { class: "text-2xl", "📋" }
                    h1 { class: "text-xl font-bold tracking-tight bg-linear-to-r from-indigo-400 to-cyan-400 bg-clip-text text-transparent",
                        "Standalone Kanban Board"
                    }
                }
                div { class: "text-xs text-slate-400 bg-slate-800/80 px-3 py-1.5 rounded-full border border-slate-700/50",
                    "Database: SQLite (Local)"
                }
            }

            // 할 일 추가 입력 폼 영역
            div { class: "max-w-4xl mx-auto px-4 mb-10",
                div { class: "flex gap-2 bg-slate-800 p-2 rounded-xl border border-slate-700 shadow-xl focus-within:border-indigo-500/50 transition-all",
                    input {
                        class: "flex-1 bg-transparent px-4 py-2.5 text-sm text-slate-100 placeholder-slate-400 focus:outline-none",
                        placeholder: "새로운 할 일을 입력하고 Enter를 누르거나 추가를 누르세요...",

                        // 💡 중요: 한글 씹힘/밀림 방지를 위해 'value' 속성은 고정하지 않고 비워둡니다.
                        oninput: move |evt| new_task_title.set(evt.value()),

                        // 엔터키 다운 시 가짜 마우스 이벤트 생성 대신 비즈니스 로직 직통 호출
                        onkeydown: move |evt| {
                            if evt.key() == dioxus::html::input_data::keyboard_types::Key::Enter {
                                perform_add_task();
                            }
                        }
                    }
                    button {
                        class: "bg-indigo-600 hover:bg-indigo-500 text-white text-sm font-semibold px-5 py-2.5 rounded-lg transition-all shadow-md active:scale-95",
                        onclick: on_button_click,
                        "추가"
                    }
                }
            }

            // 3단 대시보드 컬럼 레이아웃
            main { class: "max-w-6xl mx-auto px-4 grid grid-cols-1 md:grid-cols-3 gap-6 items-start",
                RenderColumn { title: "할 일", color: "rose", status_filter: "TODO", tasks, move_task, delete_task }
                RenderColumn { title: "진행 중", color: "amber", status_filter: "DOING", tasks, move_task, delete_task }
                RenderColumn { title: "완료됨", color: "emerald", status_filter: "DONE", tasks, move_task, delete_task }
            }
        }
    }
}

// 각 진행 상태를 나타내는 컬럼 구조 컴포넌트
#[component]
fn RenderColumn(
    title: String,
    color: String,
    status_filter: String,
    tasks: Signal<Vec<Task>>,
    move_task: EventHandler<MoveTaskPayload>,
    delete_task: EventHandler<String>,
) -> Element {
    // 해당 열의 필터 조건에 부합하는 아이템들만 정제
    let filtered_tasks: Vec<Task> = tasks
        .read()
        .iter()
        .filter(|t| t.status == status_filter)
        .cloned()
        .collect();

    // 상태 테마 색상 설정
    let (bg_badge, text_badge) = match color.as_str() {
        "rose" => ("bg-rose-500/10", "text-rose-400"),
        "amber" => ("bg-amber-500/10", "text-amber-400"),
        _ => ("bg-emerald-500/10", "text-emerald-400"),
    };

    rsx! {
        div { class: "bg-slate-800/40 border border-slate-800/80 rounded-2xl p-4 flex flex-col min-h-[500px] shadow-inner",

            // 컬럼 상단 헤더 배지
            div { class: "flex items-center justify-between mb-4 pb-2 border-b border-slate-800/60",
                div { class: "flex items-center space-x-2",
                    h3 { class: "font-semibold text-slate-300 text-sm tracking-wide", "{title}" }
                    span { class: "text-xs font-bold px-2.5 py-0.5 rounded-full {bg_badge} {text_badge}", "{filtered_tasks.len()}" }
                }
            }

            // 태스크 카드 나열 영역
            div { class: "space-y-3 flex-1",
                if filtered_tasks.is_empty() {
                    // 카드가 빈 상태일 때 표시할 UI 플래그
                    div { class: "h-36 border-2 border-dashed border-slate-800/80 rounded-xl flex flex-col items-center justify-center text-slate-500 text-xs space-y-1 bg-slate-900/10",
                        span { class: "text-base", "✨" }
                        span { "카드가 없습니다" }
                    }
                } else {
                    for task in filtered_tasks {
                        // 서브 컴포넌트로 데이터 위임하여 가독성 확보 및 문법 충돌 예방
                        TaskCard {
                            task: task.clone(),
                            move_task: move_task.clone(),
                            delete_task: delete_task.clone()
                        }
                    }
                }
            }
        }
    }
}

// 개별 할 일 목록 카드 컴포넌트
#[component]
fn TaskCard(
    task: Task,
    move_task: EventHandler<MoveTaskPayload>,
    delete_task: EventHandler<String>,
) -> Element {
    let is_done = task.status == "DONE";
    let button_text = if task.status == "TODO" {
        "진행하기"
    } else {
        "완료하기"
    };

    // 컴포넌트 격리를 통해 안정적인 데이터 오너십 복제 (Move 에러의 근본적 예방)
    let id_for_delete = task.id.clone();
    let id_for_move = task.id.clone();
    let status_for_move = task.status.clone();

    rsx! {
        div {
            key: "{task.id}",
            class: "group bg-slate-800/90 border border-slate-700/40 hover:border-slate-600/80 p-4 rounded-xl shadow-md transition-all duration-200 flex flex-col justify-between space-y-4 hover:-translate-y-0.5",

            // 카드 본문 텍스트
            p { class: "text-sm text-slate-200 leading-relaxed font-medium break-all", "{task.title}" }

            // 하단 조작 패널
            div { class: "flex items-center justify-between pt-2.5 border-t border-slate-700/30",
                button {
                    class: "text-slate-500 hover:text-rose-400 text-xs py-1 px-2 rounded hover:bg-rose-500/5 transition-colors",
                    onclick: move |_| delete_task.call(id_for_delete.clone()),
                    "삭제"
                }
                if !is_done {
                    button {
                        class: "text-xs font-semibold text-indigo-400 hover:text-indigo-300 bg-indigo-500/10 hover:bg-indigo-500/20 px-3 py-1.5 rounded-lg transition-all flex items-center space-x-1 active:scale-95",
                        onclick: move |_| move_task.call(MoveTaskPayload {
                            id: id_for_move.clone(),
                            current_status: status_for_move.clone(),
                        }),
                        span { "{button_text}" }
                        span { " →" }
                    }
                }
            }
        }
    }
}
