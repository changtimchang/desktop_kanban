#![allow(non_snake_case)]
use dioxus::desktop::{Config, WindowBuilder};
use dioxus::prelude::*;

mod db;
use db::Task;

const MAIN_CSS: Asset = asset!("/assets/main.css");
const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");
#[derive(Clone, Debug, PartialEq)]
pub struct DragContext {
    pub id: String,
    pub source_status: String,
}

fn main() {
    let window = WindowBuilder::new()
        .with_title("📦 백엔드 완벽 연동 칸반 보드")
        .with_inner_size(dioxus::desktop::tao::dpi::LogicalSize::new(1024.0, 768.0));

    let config = Config::new().with_window(window);

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(App);
}

fn App() -> Element {
    let mut db_pool = use_signal(|| None::<sqlx::SqlitePool>);
    let mut tasks = use_signal(Vec::<Task>::new);
    let mut new_task_title = use_signal(String::new);

    // 글로벌 드래그 상태 관리
    let mut dragging_info = use_signal(|| None::<DragContext>);
    let hover_status = use_signal(|| String::new());
    let hover_index = use_signal(|| 0_usize);

    // DB 연동 및 초기 데이터 로드 (position 정렬 필수)
    use_effect(move || {
        spawn(async move {
            if let Ok(pool) = db::init_db().await {
                db_pool.set(Some(pool.clone()));
                if let Ok(fetched_tasks) =
                    sqlx::query_as::<_, Task>("SELECT * FROM tasks ORDER BY position ASC")
                        .fetch_all(&pool)
                        .await
                {
                    tasks.set(fetched_tasks);
                }
            }
        });
    });

    // 🔄 마우스를 놓았을 때 (Drop 실행) 데이터 정렬 처리
    let handle_mouse_up = move |_| {
        let current_drag = dragging_info.read().clone();
        let target_status = hover_status.read().clone();
        let target_idx = *hover_index.read();

        if let (Some(drag), Some(pool)) = (current_drag, db_pool.read().clone()) {
            let all_tasks = tasks.read().clone();

            spawn(async move {
                if let Some(mut drag_task) = all_tasks.iter().find(|t| t.id == drag.id).cloned() {
                    // 같은 컬럼의 다른 태스크 정렬 리스트 추출
                    let mut current_col_tasks: Vec<Task> = all_tasks
                        .iter()
                        .filter(|t| t.status == target_status && t.id != drag.id)
                        .cloned()
                        .collect();

                    current_col_tasks.sort_by_key(|t| t.position);

                    drag_task.status = target_status.clone();
                    let insert_pos = target_idx.min(current_col_tasks.len());
                    current_col_tasks.insert(insert_pos, drag_task);

                    // DB에 변경된 순서(position) 일괄 덮어쓰기
                    for (idx, task) in current_col_tasks.iter().enumerate() {
                        let _ =
                            sqlx::query("UPDATE tasks SET status = ?, position = ? WHERE id = ?")
                                .bind(&target_status)
                                .bind(idx as i32)
                                .bind(&task.id)
                                .execute(&pool)
                                .await;
                    }

                    // 최신 데이터 DB에서 재조회하여 UI 강제 동기화
                    if let Ok(fetched_tasks) =
                        sqlx::query_as::<_, Task>("SELECT * FROM tasks ORDER BY position ASC")
                            .fetch_all(&pool)
                            .await
                    {
                        tasks.set(fetched_tasks);
                    }
                }
            });
        }
        dragging_info.set(None);
    };

    // 새 태스크 생성
    let perform_add_task = move || {
        let title = new_task_title.read().clone();
        if title.trim().is_empty() {
            return;
        }

        if let Some(pool) = db_pool.read().clone() {
            let all_tasks = tasks.read().clone();
            spawn(async move {
                let new_id = uuid::Uuid::new_v4().to_string();
                let max_pos = all_tasks
                    .iter()
                    .filter(|t| t.status == "TODO")
                    .map(|t| t.position)
                    .max()
                    .unwrap_or(-1);

                let new_item = Task {
                    id: new_id,
                    title,
                    status: "TODO".to_string(),
                    position: max_pos + 1,
                };

                let _ = sqlx::query(
                    "INSERT INTO tasks (id, title, status, position) VALUES (?, ?, ?, ?)",
                )
                .bind(&new_item.id)
                .bind(&new_item.title)
                .bind(&new_item.status)
                .bind(&new_item.position)
                .execute(&pool)
                .await;

                tasks.with_mut(|vec| vec.push(new_item));
                new_task_title.set(String::new());
            });
        }
    };

    let is_dragging = dragging_info.read().is_some();
    let dragged_title = if let Some(drag) = &*dragging_info.read() {
        tasks
            .read()
            .iter()
            .find(|t| t.id == drag.id)
            .map(|t| t.title.clone())
            .unwrap_or_default()
    } else {
        String::new()
    };

    rsx! {
        document::Link { rel: "stylesheet", href: MAIN_CSS } document::Link { rel: "stylesheet", href: TAILWIND_CSS }
        div {
            class: "min-h-screen bg-slate-900 text-slate-100 font-sans antialiased pb-12 select-none",
            onmouseup: handle_mouse_up,

            header { class: "sticky top-0 z-10 backdrop-blur-md bg-slate-900/80 border-b border-slate-800 px-6 py-4 flex items-center justify-between mb-8",
                h1 { class: "text-xl font-bold bg-linear-to-r from-indigo-400 to-cyan-400 bg-clip-text text-transparent", "순서 조정 칸반 보드" }
            }

            // 태스크 등록 창
            div { class: "max-w-4xl mx-auto px-4 mb-10",
                div { class: "flex gap-2 bg-slate-800 p-2 rounded-xl border border-slate-700 shadow-xl",
                    input {
                        class: "flex-1 bg-transparent px-4 py-2.5 text-sm text-slate-100 placeholder-slate-400 focus:outline-none",
                        placeholder: "카드를 입력하고 엔터...",
                        value: "{new_task_title}",
                        oninput: move |evt| new_task_title.set(evt.value()),
                        onkeydown: move |evt| {
                            if evt.key() == dioxus::html::input_data::keyboard_types::Key::Enter { perform_add_task(); }
                        }
                    }
                    button { class: "bg-indigo-600 hover:bg-indigo-500 text-white text-sm font-semibold px-5 py-2.5 rounded-lg", onclick: move |_| perform_add_task(), "추가" }
                }
            }

            // 칸반 3단 보드
            main { class: "max-w-6xl mx-auto px-4 grid grid-cols-1 md:grid-cols-3 gap-6 items-start",
                RenderColumn { title: "할 일", status_filter: "TODO", color: "rose", tasks, dragging_info, hover_status, hover_index }
                RenderColumn { title: "진행 중", status_filter: "DOING", color: "amber", tasks, dragging_info, hover_status, hover_index }
                RenderColumn { title: "완료됨", status_filter: "DONE", color: "emerald", tasks, dragging_info, hover_status, hover_index }
            }

            // 💡 마우스 트래킹 고스트 빌더 (마우스 밑에 위치하지 않도록 좌표 오프셋 설정)
            if is_dragging {
                div {
                    class: "fixed pointer-events-none z-50 bg-indigo-950/90 border-2 border-indigo-500 p-4 rounded-xl shadow-2xl opacity-85 w-72",
                    style: "left: 0px; top: 0px; transform: translate(calc(var(--mouse-x, 0px) + 15px), calc(var(--mouse-y, 0px) + 15px)); position: fixed;",
                    p { class: "text-sm text-slate-100 font-medium break-all", "{dragged_title}" }
                }
                script {
                    "window._kMove = (e) => {{
                        document.documentElement.style.setProperty('--mouse-x', e.clientX + 'px');
                        document.documentElement.style.setProperty('--mouse-y', e.clientY + 'px');
                    }};
                    window.removeEventListener('mousemove', window._kMove);
                    window.addEventListener('mousemove', window._kMove);"
                }
            }
        }
    }
}

// 📦 컬럼 컴포넌트
#[component]
fn RenderColumn(
    title: String,
    status_filter: String,
    color: String,
    tasks: Signal<Vec<Task>>,
    dragging_info: Signal<Option<DragContext>>,
    mut hover_status: Signal<String>,
    mut hover_index: Signal<usize>,
) -> Element {
    let mut filtered_tasks: Vec<Task> = tasks
        .read()
        .iter()
        .filter(|t| t.status == status_filter)
        .cloned()
        .collect();
    filtered_tasks.sort_by_key(|t| t.position);

    let is_currently_dragging = dragging_info.read().is_some();
    let current_drag_id = dragging_info.read().as_ref().map(|d| d.id.clone());

    let border_col = match color.as_str() {
        "rose" => "border-slate-800/80 hover:border-rose-500/30",
        "amber" => "border-slate-800/80 hover:border-amber-500/30",
        _ => "border-slate-800/80 hover:border-emerald-500/30",
    };

    let col_status = status_filter.clone();

    rsx! {
        div {
            class: "bg-slate-800/40 border rounded-2xl p-4 flex flex-col min-h-[550px] shadow-inner transition-all duration-200 {border_col}",

            // 컬럼 빈 영역 감지 보정
            onmouseenter: move |_| {
                if is_currently_dragging {
                    hover_status.set(col_status.clone());
                    hover_index.set(filtered_tasks.len());
                }
            },

            div { class: "flex items-center justify-between mb-4 pb-2 border-b border-slate-800/60",
                h3 { class: "font-semibold text-slate-300 text-sm tracking-wide", "{title}" }
                span { class: "text-xs font-bold px-2.5 py-0.5 rounded-full bg-slate-800 text-slate-400", "{filtered_tasks.len()}" }
            }

            div { class: "space-y-3 flex-1 flex flex-col",
                if filtered_tasks.is_empty() {
                    div { class: "flex-1 border-2 border-dashed border-slate-800/50 rounded-xl flex flex-col items-center justify-center text-slate-500 text-xs p-8",
                        "여기로 마우스 이동"
                    }
                } else {
                    for (index, task) in filtered_tasks.iter().enumerate() {
                        div {
                            key: "{task.id}",
                            class: if current_drag_id == Some(task.id.clone()) { "opacity-25" } else { "opacity-100" },

                            // 카드 위로 마우스가 지나갈 때 인덱스 캡처 메커니즘 통합
                            onmouseenter: {
                                let item_status = status_filter.clone();
                                move |_| {
                                    if is_currently_dragging {
                                        hover_status.set(item_status.clone());
                                        hover_index.set(index);
                                    }
                                }
                            },

                            TaskCard {
                                task: task.clone(),
                                dragging_info
                            }
                        }
                    }
                }
            }
        }
    }
}

// 📇 카드 컴포넌트
#[component]
fn TaskCard(task: Task, mut dragging_info: Signal<Option<DragContext>>) -> Element {
    let card_id = task.id.clone();
    let card_status = task.status.clone();
    let is_dragging = dragging_info.read().is_some();

    rsx! {
        div {
            // 마우스 클릭 시 가상 드래그 상태 개시
            onmousedown: move |e| {
                if e.data.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
                    dragging_info.set(Some(DragContext {
                        id: card_id.clone(),
                        source_status: card_status.clone(),
                    }));
                }
            },

            // 💡 [드롭 먹통 해결의 핵심] 드래그 중일 때는 카드 자체의 마우스 포인터 이벤트 레이어를 꺼버립니다 (pointer-events-none).
            // 이렇게 하면 고스트 프리뷰가 다른 카드 위를 지나갈 때 '밑바닥에 깔려있는 부모 컨테이너 div'의 onmouseenter가 100% 온전하게 작동합니다!
            class: if is_dragging {
                "group bg-slate-800 border border-slate-700/40 p-4 rounded-xl shadow-md cursor-grab active:cursor-grabbing pointer-events-none"
            } else {
                "group bg-slate-800 border border-slate-700/40 hover:border-indigo-500/50 p-4 rounded-xl shadow-md cursor-grab active:cursor-grabbing"
            },

            div { class: "flex justify-between items-start gap-2",
                p { class: "text-sm text-slate-200 font-medium break-all", "{task.title}" }
                span { class: "text-slate-600 group-hover:text-slate-400 text-xs", "⣿" }
            }
        }
    }
}
