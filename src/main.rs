use core::slice;
use std::collections::{BTreeMap, HashMap};
use std::env::args;
use std::fmt::format;
use std::io::{self, BufRead, BufReader, Write};
use std::ops::ControlFlow::Break;
use std::path::Path;
use std::process::{Command, Stdio};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

fn find_executables(input: &str) -> Vec<String> {
    let path = std::env::var("PATH").ok().unwrap_or_default();

    let mut matches = Vec::new();

    if "echo".starts_with(input) {
        matches.push("echo".to_string());
    }
    if "exit".starts_with(input) {
        matches.push("exit".to_string());
    }

    for dir in std::env::split_paths(&path) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                if let Ok(name) = entry.file_name().into_string() {
                    if name.starts_with(input) {
                        matches.push(name);
                    }
                }
            }
        }
    }
    matches.sort();
    matches.dedup();

    matches
}

fn find_completions(arg: &str) -> Vec<String> {
    let (dir_path, prefix) = match arg.rfind('/') {
        Some(slash_index) => {
            let dp = &arg[..=slash_index];
            let pfx = &arg[slash_index + 1..];
            (dp, pfx)
        }
        None => (".", arg),
    };

    std::fs::read_dir(dir_path)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_string();
            if name.starts_with(prefix) {
                let full_path = if dir_path == "." {
                    name.clone()
                } else {
                    format!("{}{}", dir_path, name)
                };

                let is_directory = std::fs::metadata(&full_path)
                    .map(|m| m.is_dir())
                    .unwrap_or(false);

                if is_directory {
                    if dir_path == "." {
                        Some(format!("{}/", name))
                    } else {
                        Some(format!("{}{}/", dir_path, name))
                    }
                } else {
                    if dir_path == "." {
                        Some(name)
                    } else {
                        Some(full_path)
                    }
                }
            } else {
                None
            }
        })
        .collect::<Vec<String>>()
}

fn resolve_executable(name: &str, path_env: &str, delimiter: char) -> Option<String> {
    if (name.contains('/') || name.contains('\\')) && std::path::Path::new(name).is_file() {
        return Some(name.to_string());
    }

    for dir in path_env.split(delimiter) {
        let mut full_path = format!("{dir}/{name}");
        let mut exists = std::path::Path::new(&full_path).exists();

        if !exists && cfg!(windows) {
            let exe_path = format!("{dir}/{name}.exe");
            if std::path::Path::new(&exe_path).exists() {
                full_path = exe_path;
                exists = true;
            }
        }

        if exists {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(metadata) = std::fs::metadata(&full_path) {
                    if metadata.permissions().mode() & 0o111 == 0 {
                        continue;
                    }
                } else {
                    continue;
                }
            }
            return Some(full_path);
        }
    }

    None
}

fn is_valid_ident(name: &str) -> bool {
    if !name.is_empty() {
       name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && 

       name.chars().skip(1).all(|a| a.is_ascii_alphanumeric() || a=='_') 

       
    } else {
        false
    }
}

fn word_level(word: &str, store: &std::collections::BTreeMap<String, String>) -> String {

     

    let mut out = String::new();

    let mut i = 0;

while i < word.len() {
    
    let ch = word[i..].chars().next().unwrap();
    if ch == '$' {
        let start = i + ch.len_utf8();

        let mut end = start;

        
         if word[start..].starts_with('{') {
            let name_start = start + 1;

            match word[name_start..].find('}') {
                Some(rel_close) => {
                    let close_idx = name_start + rel_close;

                    let candidate = &word[name_start..close_idx];

                    if is_valid_ident(candidate) {
                       match store.get(candidate) {

                        Some(val) => {
                            out.push_str(val);

                        
                        }

                        None => {}
                        
                       }

                       i = close_idx + 1; 
                    } else {
                        out.push_str("${");

                        i = close_idx + 1;
                    }
                }

                None => {
                    out.push_str("${");
                    i = name_start;

                }
            }

         } else {
             match word[start..].chars().next() {
            Some(first) => {

                if 
                    first.is_ascii_alphabetic() || first == '_' {

                end += first.len_utf8();

                let base = end;
                for (idx,c) in word[end..].char_indices() {
                   

                    if c.is_ascii_alphanumeric() || c == '_' {
                        end = base + idx + c.len_utf8();
                    } else {
                        break;
                    }

                    



                }

                 let var_name = &word[start..end];
                match store.get(var_name) {
                    Some(val) => {
                        out.push_str(val);
                    }

                    None => {

                    }

                    
                }

                i = end;





                }  
                
                
                else {
                    out.push('$');
                    i=start;
                }
                
                 
                 
               


            }

            None => {
                out.push('$');
                i = start;
            }
        }
         }        

        
    } else {
        out.push(ch);

        i += ch.len_utf8();
    }
     
      
       
    }

    out 


}

fn main() {
    let mut last_tab_input: Option<String> = None;

    let mut collector = HashMap::new();

    let mut job_counter = 0;

    struct JobStorage {
        number: u64,
        process_id: u32,
        original_command_string: String,
        done_command_string: String,
        status: String,
        child: std::process::Child,

    }

    let mut job_entries: Vec<JobStorage> = Vec::new();

    let mut storage: Vec<String> = Vec::new();

    let mut flushed_count = 0;

    let mut store : std::collections::BTreeMap<String, String> = BTreeMap::new();



    match std::env::var("HISTFILE") {

        Ok(file_path) => {
            if file_path.is_empty() {
                return;
            }

             let path = std::path::Path::new(&file_path);

                let hist_path = std::fs::read_to_string(path);

                match hist_path {
                    Ok(file_content) => {
                    
                       for line in file_content.lines() {
                        if !line.trim().is_empty() {
                            storage.push(line.trim().to_owned());

                            
                        } 

                        
                       }
                       flushed_count = storage.len();


                    

                    
                    }
                    Err(_) => {}
                   
                }
        }


        Err(std::env::VarError::NotPresent) => {}

        Err(_) => {}
    }




    loop {
        for job in job_entries.iter_mut() {
        if let Ok(Some(status)) = job.child.try_wait() {
            if status.success() {
                job.status = "Done".to_string();
            }
        }
    }

    

    let snapshot: Vec<(u64, String, String)> = job_entries
        .iter()
        .filter(|job| job.status == "Done")
        .map(|job| {
            
            (job.number, job.status.clone(),job.done_command_string.clone(), )
        })
        .collect();

    job_entries.retain(|job| job.status != "Done");

    let mut remaining_numbers: Vec<u64> = job_entries.iter().map(|job| job.number).collect();
    remaining_numbers.sort_by(|a, b| b.cmp(a));
    let highest = remaining_numbers.first().copied();
    let second_highest = remaining_numbers.get(1).copied();

    for (num, status, cmd) in snapshot {
        let marker = if Some(num) == highest {
            "+"
        } else if Some(num) == second_highest {
            "-"
        } else {
            " "
        };

        println!("[{}]{}  {:<24}  {}", num, marker, status, cmd);
    }





        print!("$ ");
        io::stdout().flush().unwrap();

        let stdin = io::stdin();

        crossterm::terminal::enable_raw_mode().unwrap();

        let mut input = String::new();

                let mut cursor: Option<usize> = None;

                    let mut draft_buffer: Option<String> = None;

        loop {
            let event = crossterm::event::read().unwrap();

            
            

            match event {
                Event::Key(key_event) => {
                    //  Only process key press events on Windows to prevent duplication.
                    if key_event.kind != KeyEventKind::Press {
                        continue;
                    }

                    if key_event.modifiers.contains(KeyModifiers::CONTROL)
                        && key_event.code == KeyCode::Char('c')
                    {
                        println!("^C");
                        crossterm::terminal::disable_raw_mode().unwrap();
                        std::process::exit(0);
                    }



                    match key_event.code {
                        crossterm::event::KeyCode::Char(c) => {
                            input.push(c);
                            print!("{}", c);
                            io::stdout().flush().unwrap();

                            last_tab_input = None;
                        }

                        crossterm::event::KeyCode::Backspace => {
                            if !input.is_empty() {
                                input.pop();

                                print!("\x08 \x08");
                                io::stdout().flush().unwrap();

                                last_tab_input = None;
                            }
                        }

 crossterm::event::KeyCode::Tab => {
    let tokens = input.split_whitespace().collect::<Vec<&str>>();

    if !tokens.is_empty() {
        let command_name = tokens[0];

            if let Some(script_path) = collector.get(command_name) {
           let (arg2, arg3) =  if input.ends_with(' ') {
                let a3 = if tokens.len() > 1 { *tokens.last().unwrap() } else { "" };
                ("", a3)
            } else {
                let a2 = *tokens.last().unwrap();
                let a3 = if tokens.len() >= 2 { tokens[tokens.len() - 2] } else { "" };
                (a2, a3) 
            };

            let val = input.len().to_string();
       let output = std::process::Command::new(&script_path)
                .arg(command_name)
                .arg(arg2)
                .arg(arg3)
                .env("COMP_LINE", &input)
                .env("COMP_POINT", val)
                .output()
                .expect("Error");
        

             let stdout_str = String::from_utf8_lossy(&output.stdout);


            let mut candidates = stdout_str.lines().filter(|s| !s.is_empty()).collect::<Vec<&str>>();
           
            

            candidates.sort();

            if candidates.is_empty() {
                print!("\x07");
                io::stdout().flush().unwrap();

                last_tab_input = None;
            } else if candidates.len() == 1 {
                if !arg2.is_empty() {
                    input.truncate(input.len() - arg2.len());
                }
                    input.push_str(candidates[0]);

                    input.push(' ');
                    print!("\r\x1b[K$ {}", input);

                    io::stdout().flush().unwrap();
                    last_tab_input = None;
                
            } else {
                let first = candidates[0];

                let last = candidates[candidates.len() - 1];

               let prefix_len =  first.chars().zip(last.chars()).take_while(|(a,b)| a == b).map(|(c,_)| c.len_utf8()).sum::<usize>();

                let lcp = &first[..prefix_len];

                if lcp.len() > arg2.len() {
                    if !arg2.is_empty() {
                    input.truncate(input.len() - arg2.len());

                   
                }

                 input.push_str(lcp);
                        print!("\r\x1b[K$ {}", input);
                        io::stdout().flush().unwrap();
                        last_tab_input = None;


                } else {
                    if last_tab_input.as_ref() == Some(&input) {
                println!();

                println!("{}", candidates.join("  "));
                print!("\r\x1b[K$ {}", input);

                io::stdout().flush().unwrap();
                last_tab_input = None;
               } else {
                   print!("\x07");
                   io::stdout().flush().unwrap();

                   last_tab_input = Some(input.clone());
               }
                }

                

               
            }

            continue;
            

       
       


    }
    }

  
     

    
   
    
    


    let trimmed_input = input.trim_end();
    let space_idx = trimmed_input.rfind(' ');
    
    let mut matches = match space_idx {
        Some(idx) => {
            find_completions(&trimmed_input[idx + 1..])
        }

        None => {
            find_executables(trimmed_input)
        }
    };

    matches.sort();

    if matches.is_empty() {
        print!("\x07");
        io::stdout().flush().unwrap();

        last_tab_input = None;
    } else if matches.len() == 1 {
        let cmd = &matches[0];

        if let Some(space_idx) = input.rfind(' ') {
            input.truncate(space_idx + 1);

            input.push_str(cmd);
            if !cmd.ends_with('/') {
                input.push(' ');
            }

            print!("\r\x1b[K$ {}", input);
        } else {
            let characters = &cmd[input.len()..];
            input.push_str(characters);
            if !cmd.ends_with('/') {
                input.push(' ');
                print!("{} ", characters);
            } else {
                print!("{}", characters);
            }
        }

        io::stdout().flush().unwrap();
        last_tab_input = None;
    } else {
        if let Some(shortest) = matches.iter().min_by_key(|s| s.len()) {
            let character = shortest.chars().enumerate();
            let mut lcp_len = 0;
            for (i, c) in character {
                if matches.iter().all(|s| s.chars().nth(i) == Some(c)) {
                    lcp_len += 1;
                } else {
                    break;
                }
            }

            let lcp = &shortest[..lcp_len];

            let current_token = if let Some(space_idx) = trimmed_input.rfind(' ') {
                trimmed_input[space_idx + 1..].to_string()
            } else {
                trimmed_input.to_string()
            };

            let token_basename = if let Some(slash_idx) = current_token.rfind('/') {
                current_token[slash_idx + 1..].to_string()
            } else {
                current_token
            };

            // Mutually exclusive: either we extend the LCP or we fall back to double-tab behavior
            if lcp > token_basename.as_str() {
                let extra = &lcp[token_basename.len()..];

                input.push_str(extra);

                // Cleanly redraw the prompt line so the terminal stays fully synchronized
                print!("\r\x1b[K$ {}", input);

                io::stdout().flush().unwrap();
                last_tab_input = None;
            } else {
                // Fallback: double-tab tracking and listing
                if last_tab_input.as_ref() == Some(&input) {
                    println!();
                    println!("{}", matches.join("  "));
                    print!("$ {}", input);
                    io::stdout().flush().unwrap();
                    last_tab_input = None;
                } else {
                    print!("\x07");
                    io::stdout().flush().unwrap();

                    last_tab_input = Some(input.clone());
                }
            }
        }
    }
}
                       crossterm::event::KeyCode::Enter => {
                            println!();
                            break; 
                        }

                        crossterm::event::KeyCode::Up => {
                            if storage.is_empty() {
                                continue;
                            }

                            if cursor.is_none() {
                                draft_buffer = Some(input.clone());
                            }

                            let next_idx = match cursor {
                                Some(idx) => idx.saturating_sub(1),

                                None => storage.len().saturating_sub(1),
                            };

                            cursor = Some(next_idx);

                            if let Some(entry) = storage.get(next_idx) {
                                input.clear();
                                input.push_str(entry);
                                print!("\r\x1b[K$ {}", input);
                                io::stdout().flush().unwrap();
        last_tab_input = None;
                            }
                        }

                        crossterm::event::KeyCode::Down => {
                            let next_idx = match cursor {
                                Some(idx) => idx.saturating_add(1),

                                None => continue
                            };

                            if next_idx < storage.len() {
                                cursor = Some(next_idx);

                                if let Some(entry) = storage.get(next_idx) {
                                input.clear();
                                input.push_str(entry);
                                print!("\r\x1b[K$ {}", input);
                                io::stdout().flush().unwrap();
        last_tab_input = None;
                            }

                                

                            } else {
                                cursor = None;

                                input = draft_buffer.take().unwrap_or_default();
                                print!("\r\x1b[K$ {}", input);
                                io::stdout().flush().unwrap();
        last_tab_input = None;
                            }
                            
                             

                        }
                        _ => {}
                    }
                }

                _ => {}
            }
        }
        if input.is_empty() {
            continue;
        }

       let trimmed_slice = input.trim();

        if !trimmed_slice.is_empty() {
            storage.push(trimmed_slice.to_owned());
        }

    


        let mut args: Vec<String> = Vec::new();

        let mut current_arg = String::new();

        let mut in_single_quote = false;

        let mut in_double_quote = false;

        let mut is_escaped = false;

        let mut redirect_file: Option<std::fs::File> = None;

        let mut stderr_redirect_file: Option<std::fs::File> = None;

        
        let mut chars = input.chars().peekable();
        while let Some(c) = chars.next() {
            if in_single_quote {
                if c == '\'' {
                    in_single_quote = false;
                } else {
                    current_arg.push(c);
                }
            } else if in_double_quote {
                if c == '"' {
                    in_double_quote = false;
                } else if c == '\\' {
                    if let Some(&next_char) = chars.peek() {
                        if next_char == '"' || next_char == '\\' {
                            chars.next();
                            current_arg.push(next_char);
                        } else {
                            current_arg.push(c);
                        }
                    } else {
                        current_arg.push(c);
                    }
                } else {
                    current_arg.push(c);
                }
            } else if is_escaped {
                current_arg.push(c);

                is_escaped = false;
            } else if c == '\'' {
                in_single_quote = true;
            } else if c == '"' {
                in_double_quote = true;
            } else if c == '\\' {
                is_escaped = true;
            } else if c.is_whitespace() {
                if !current_arg.is_empty() {
                    args.push(current_arg);
                    current_arg = String::new();
                } else {
                }
            } else {
                current_arg.push(c);
            }
        }

        if !current_arg.is_empty() {
            args.push(current_arg);
        }

        let mut is_background = false;

        if args.last().map(|s| s.as_str()) == Some("&") {
            args.pop();

            is_background = true;
            
        }

      if args.is_empty() { continue; }  

if args.iter().any(|s| s == "|") {
    let path_env = std::env::var("PATH").unwrap_or_default();
    let delimiter = if cfg!(windows) { ';' } else { ':' };

    let mut stages: Vec<&[String]> = Vec::new();
    let mut start = 0;
    for (i, token) in args.iter().enumerate() {
        if token == "|" {
            stages.push(&args[start..i]);
            start = i + 1;
        }
    }
    stages.push(&args[start..]);

    if stages.is_empty() || stages.iter().any(|s| s.is_empty()) {
        println!("Error");
        continue;
    }

    let mut prev_stdin: Option<std::process::Stdio> = None;
    let mut prev_child_stdout: Option<std::process::ChildStdout> = None;
    let mut prev_pipe_data: Option<String> = None;
    let mut children: Vec<std::process::Child> = Vec::new();
    let mut pipeline_failed = false;
    let mut should_exit = false;

    for (idx, stage) in stages.iter().enumerate() {
        let total_stages = stages.len();
        let is_last = idx + 1 == total_stages;

        let expanded_stage: Vec<String> = stage.iter().map(|word| word_level(word, &store)).collect();


        let cmd_name = expanded_stage[0].as_str();
        let cmd_args = &expanded_stage[1..];
        let is_builtin = matches!(cmd_name, "echo" | "type" | "exit" | "history" | "declare");

        if !is_builtin {
            let Some(cmd_path) = resolve_executable(cmd_name, &path_env, delimiter) else {
                println!("{cmd_name}: not found");
                pipeline_failed = true;
                break;
            };

            let mut cmd = std::process::Command::new(cmd_path);
            cmd.args(cmd_args);

            let mut piped_text: Option<String> = None;
            if let Some(text) = prev_pipe_data.take() {
                drop(prev_stdin.take());
                drop(prev_child_stdout.take());
                piped_text = Some(text);
                cmd.stdin(std::process::Stdio::piped());
            } else if let Some(stdout) = prev_child_stdout.take() {
                drop(prev_stdin.take());
                cmd.stdin(std::process::Stdio::from(stdout));
            } else if let Some(stdin_pipe) = prev_stdin.take() {
                cmd.stdin(stdin_pipe);
            }

            if !is_last {
                cmd.stdout(std::process::Stdio::piped());
            } else {
                cmd.stdout(std::process::Stdio::inherit());
            }

            match cmd.spawn() {
                Ok(mut child) => {
                    if let Some(text) = piped_text {
                        if let Some(mut stdin) = child.stdin.take() {
                            let _ = std::io::Write::write_all(&mut stdin, text.as_bytes());
                        }
                    }

                    if !is_last {
                        if let Some(stdout) = child.stdout.take() {
                            prev_child_stdout = Some(stdout);
                        }
                    }
                    children.push(child);
                }
                Err(_) => {
                    pipeline_failed = true;
                    break;
                }
            }
        } else {
            let mut incoming_lines: Vec<String> = Vec::new();
            if let Some(text) = prev_pipe_data.take() {
                drop(prev_stdin.take());
                drop(prev_child_stdout.take());
                incoming_lines.extend(text.lines().map(ToString::to_string));
            } else if let Some(stdout) = prev_child_stdout.take() {
                drop(prev_stdin.take());
                use std::io::BufRead;
                let reader = std::io::BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    incoming_lines.push(line);
                }
            } else if let Some(stdin_pipe) = prev_stdin.take() {
                drop(stdin_pipe);
            }

            let mut out = String::new();
            match cmd_name {
                "echo" => {
                    if !cmd_args.is_empty() {
                        out.push_str(&cmd_args.join(" "));
                        out.push('\n');
                    } else {
                        for line in incoming_lines {
                            out.push_str(&line);
                            out.push('\n');
                        }
                    }
                }
                "type" => {
                    for arg in cmd_args {
                        if matches!(arg.as_str(), "echo" | "type" | "exit" | "history" | "declare") {
                            out.push_str(&format!("{arg} is a shell builtin\n"));
                        } else if let Some(resolved) =
                            resolve_executable(arg, &path_env, delimiter)
                        {
                            out.push_str(&format!("{arg} is {resolved}\n"));
                        } else {
                            out.push_str(&format!("{arg}: not found\n"));
                        }
                    }
                }
                "exit" => {
                    match std::env::var("HISTFILE") {

                   
                    Ok(raw_path) => {

                         if raw_path.trim().is_empty() {
                           
                            
                        } else {
                            
                        let path = std::path::Path::new(&raw_path);

                         let option = std::fs::OpenOptions::new().create(true).append(true).open(path);

                         match option {
                            Ok(mut file) => {
                             let start =    flushed_count.min(storage.len());

                                let mut write_failed = false;
                            for item in    storage[start..].iter() {
                               match std::io::Write::write_all(&mut file, item.as_bytes()) {
                                Ok(()) => {}

                                Err(_) => {
                                    write_failed = true;

                                   break;                                }
                               }

                              match   std::io::Write::write_all(&mut file, b"\n") {
                                Ok(()) => {}

                                Err(_) => {
                                   write_failed = true;

                                   break;

                                }
                              }
                               }

                             if !write_failed {
                                match file.flush() {
                                Ok(()) => {
                                    flushed_count = storage.len();

                                    
                                }

                                Err(_) => {
                                    write_failed = true;

                                  
                                }
                             }
                             }


                             if write_failed {
                                eprintln!("Error");
                             }

                             
                             
                             
                            }

                            Err(_) => {
                                eprintln!("Error");
                                
                            }
                         }

                    }
                        }


                   
                    Err(_) => {
                        

                    }

                        

                         

                    

                };



                    should_exit = true;
                    break;
                }

                "history" => {
    
    match cmd_args.first() {

        Some(first) => {
            if first.as_str() == "-r" {
                let file_path = cmd_args.get(1);

                  match file_path {
                    Some(raw_path) => {
                        

                         let path = std::path::Path::new(&raw_path);

                let string_path = std::fs::read_to_string(path);

                 match string_path {
                    Ok(file_content) => {
                       for line in file_content.lines() {
                        if !line.trim().is_empty() {
                            storage.push(line.trim().to_owned());

                            
                        } 

                        
                       }
                       


                    }
                    Err(_) => {
                        out.push_str("Error\n");
                        
                    }
                }

                    }

                    None => {
                        out.push_str("Error\n");
                        

                    }

                    

                };

               
               
            } else if first.as_str() == "-w" {
                            match cmd_args.get(1) {
                                 Some(raw_path) => {
                        

                         let path = std::path::Path::new(&raw_path);

                       let mut contents =   storage.join("\n");

                       if !storage.is_empty() {
                        contents.push_str("\n");
                       }

                       let result =   std::fs::write(path, contents);

                       match result {
                        Ok(()) => {

                        }

                        Err(_) => {
                            out.push_str("Error\n");
                        }
                       }

                       

                            }

                            None => {
                                out.push_str("Error\n");
                        
                            }
                        }
                        } else if first.as_str() == "-a" {
                            match cmd_args.get(1) {
                    Some(raw_path) => {
                        

                         let path = std::path::Path::new(&raw_path);

                         let option = std::fs::OpenOptions::new().create(true).append(true).open(path);

                         match option {
                            Ok(mut file) => {
                             let start =    flushed_count.min(storage.len());

                                let mut write_failed = false;
                            for item in    storage[start..].iter() {
                               match std::io::Write::write_all(&mut file, item.as_bytes()) {
                                Ok(()) => {}

                                Err(_) => {
                                    write_failed = true;

                                   break;                                }
                               }

                              match   std::io::Write::write_all(&mut file, b"\n") {
                                Ok(()) => {}

                                Err(_) => {
                                   write_failed = true;

                                   break;

                                }
                              }
                               }

                             if !write_failed {
                                match file.flush() {
                                Ok(()) => {
                                    flushed_count = storage.len();

                                    
                                }

                                Err(_) => {
                                    write_failed = true;

                                  
                                }
                             }
                             }


                             if write_failed {
                                 out.push_str("Error\n");
                             }

                             
                             
                             
                            }

                            Err(_) => {
                                 out.push_str("Error\n");
                                
                            }
                         }

                    }

                    None => {
                         out.push_str("Error\n");
                        

                    }

                    

                };
                        } 
            
            
            else {
                let count = first.as_str().parse::<usize>();

                match count {
                    Ok(n) => {
                        let starting_index = storage.len().saturating_sub(n);

                      for (i,entry) in storage.iter().enumerate().skip(starting_index)
  {
    out.push_str(&format!( "{:>5}  {entry}\n", i+1));
                      }
                      
                        
                    }

                    Err(_) => {
                        out.push_str("Error\n");
                        
                    }
                }
            }


        }


        None => {
            for (i,entry) in storage.iter().enumerate().skip(0)
  {
    out.push_str(&format!( "{:>5}  {entry}\n", i+1));
    
                      }
        }
    }
}

"declare" => {
    let mut print_mode = false;

        let mut after_double_dash = false;

        let mut had_error = false;

        let mut operands: Vec<&str> = Vec::new();

        
        for item in cmd_args {
            if !after_double_dash && item == "--" {
                after_double_dash = true;
            } else if !after_double_dash && item == "-p" {
               print_mode = true;
            } else if !after_double_dash && item.starts_with('-')  {
               out.push_str("Error\n");
                had_error = true;
                break;
            } else {
                operands.push(item.as_str());
            }
        }

       if ! had_error {
        if print_mode {
            if operands.is_empty() {

                for (key, value) in store.iter() {
                    out.push_str(&format!("declare -- {key}=\"{value}\"\n"));
                }
                
            } else {
                for name in &operands {
                match store.get(*name) {
                   Some(val) => {
                    out.push_str(&format!("declare -- {name}=\"{val}\"\n"));
                    
                   } 

                   None => {
                    out.push_str(&format!("declare: {name}: not found\n"));
                    had_error = true;

                   }
                }
            }
            }
        } else  {
            for operand in &operands {
               match operand.split_once('=') {
                Some((name, val)) => {
                    if is_valid_ident(name) {
                        store.insert(name.to_owned(), val.to_owned());
                    } else {
                        out.push_str(&format!("declare: `{operand}`: not a valid identifier\n"));
had_error = true;
                    }
                }

                None => {
                    out.push_str("Error\n");
                    had_error = true;
                }
               }

            }
        }
    }
    

    
}
                _ => {}
            }

            if !is_last {
                prev_pipe_data = Some(out);
            } else {
                use std::io::Write;
                print!("{out}");
                let _ = std::io::stdout().flush();
            }
        }
    }

    drop(prev_stdin.take());
    drop(prev_child_stdout.take());

    for mut child in children {
        let _ = child.wait();
    }

    let _ = pipeline_failed;
    if should_exit {
        break;
    }
    continue;
}                    
                   
                
                    

                

          


        
        if args.len() >= 2 {
            if args[args.len() - 2] == ">"
                || args[args.len() - 2] == "1>"
                || args[args.len() - 2] == "2>"
                || args[args.len() - 2] == "1>>"
                || args[args.len() - 2] == ">>"
                || args[args.len() - 2] == "2>>"
            {
                let target_filename = args.pop();
                let redirection_operator = args.pop();

                match target_filename {
                    Some(file) => {
                        // 1. Create parent directories and file once
                        if let Some(parent) = std::path::Path::new(&file).parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }

                        // 2. Route the file handle to the correct stream variable
                        match redirection_operator.as_deref() {
                            Some(">") | Some("1>") => {
                                redirect_file = Some(
                                    std::fs::File::create(&file).expect("Failed to create file"),
                                );
                            }
                            Some("2>") => {
                                stderr_redirect_file = Some(
                                    std::fs::File::create(&file).expect("Failed to create file"),
                                );
                            }

                            Some(">>") | Some("1>>") => {
                                redirect_file = Some(
                                    std::fs::OpenOptions::new()
                                        .write(true)
                                        .create(true)
                                        .append(true)
                                        .open(&file)
                                        .expect("Failed to open file for appending"),
                                );
                            }

                            Some("2>>") => {
                                stderr_redirect_file = Some(
                                    std::fs::OpenOptions::new()
                                        .write(true)
                                        .create(true)
                                        .append(true)
                                        .open(&file)
                                        .expect("Failed to open file for appending"),
                                )
                            }
                            _ => {}
                        }
                    }
                    None => {}
                }
            }
        }

        let expanded_args: Vec<String> = args.iter().map(|word| word_level(word, &store)).collect();


        let command = expanded_args[0].as_str();
        let args = &expanded_args[1..];

        match command {
            "exit" => {
                match std::env::var("HISTFILE") {

                   
                    Ok(raw_path) => {

                         if raw_path.trim().is_empty() {
                           
                            
                        } else {
                            
                        let path = std::path::Path::new(&raw_path);

                         let option = std::fs::OpenOptions::new().create(true).append(true).open(path);

                         match option {
                            Ok(mut file) => {
                             let start =    flushed_count.min(storage.len());

                                let mut write_failed = false;
                            for item in    storage[start..].iter() {
                               match std::io::Write::write_all(&mut file, item.as_bytes()) {
                                Ok(()) => {}

                                Err(_) => {
                                    write_failed = true;

                                   break;                                }
                               }

                              match   std::io::Write::write_all(&mut file, b"\n") {
                                Ok(()) => {}

                                Err(_) => {
                                   write_failed = true;

                                   break;

                                }
                              }
                               }

                             if !write_failed {
                                match file.flush() {
                                Ok(()) => {
                                    flushed_count = storage.len();

                                    
                                }

                                Err(_) => {
                                    write_failed = true;

                                  
                                }
                             }
                             }


                             if write_failed {
                                eprintln!("Error");
                             }

                             
                             
                             
                            }

                            Err(_) => {
                                eprintln!("Error");
                                
                            }
                         }

                    }
                        }


                   
                    Err(_) => {
                        

                    }

                        

                         

                    

                };
                


                break;
            }

            "echo" => match redirect_file {
                Some(ref mut file) => {
                    writeln!(file, "{}", args.join(" ")).expect("Failed to write to file")
                }
                None => {
                    println!("{}", args.join(" "));
                }
            },

            "type" => {
                if let Some(target) = args.first() {
                    match target.as_str() {
                        "echo" | "type" | "exit" | "pwd" | "cd" | "complete" | "jobs" | "history" | "declare" => {
                            println!("{} is a shell builtin", target);
                        }
                        _ => {
                            let path = std::env::var("PATH").unwrap_or_default();
                            let delimiter = if cfg!(windows) { ';' } else { ':' };
                            let path_dir = path.split(delimiter);
                            let mut found = false;

                            for dir in path_dir {
                                let full_path = format!("{dir}/{target}");
                                let file_path = std::path::Path::new(&full_path);

                                if file_path.exists() {
                                    #[cfg(unix)]
                                    {
                                        use std::os::unix::fs::PermissionsExt;
                                        if let Ok(metadata) = std::fs::metadata(file_path) {
                                            if metadata.permissions().mode() & 0o111 == 0 {
                                                continue;
                                            }
                                        } else {
                                            continue;
                                        }
                                    }

                                    println!("{} is {}", target, full_path);
                                    found = true;
                                    break;
                                }
                            }

                            if !found {
                                println!("{target}: not found");
                            }
                        }
                    }
                }
            }

            "pwd" => {
                let cur_dir = std::env::current_dir().expect("Failed to get current directory");

                println!("{}", cur_dir.display());
            }

            "cd" => {
                if let Some(target) = args.first() {
                    // Resolve ~ to HOME (Unix/Mac) or USERPROFILE (Windows), or keep the original target
                    let resolved_target = if *target == "~" {
                        if let Ok(home) = std::env::var("HOME") {
                            home
                        } else if let Ok(profile) = std::env::var("USERPROFILE") {
                            profile
                        } else {
                            println!("cd: ~: Home directory not set");
                            return;
                        }
                    } else {
                        target.to_string()
                    };

                   
                    let cur_dir = std::env::set_current_dir(&resolved_target);

                    match cur_dir {
                        Ok(()) => {}

                        Err(_) => {
                            println!("cd: {target}: No such file or directory")
                        }
                    }
                }
            }

            "complete" => {
                
                if !args.is_empty() {
                    let first = args
                    .get(0).unwrap();
                     
                    if first.as_str() == "-p" {
                        let second = args.get(1).unwrap();

                       match collector.get(second) {
                        Some(script_path) => {
                            println!("complete -C '{script_path}' {second}");
                        }

                        None => {
                            println!("complete: {second}: no completion specification");
                        }
                       }
                    } else if first.as_str() == "-C" {
                        let script_path = args.get(1).unwrap().to_string();

                        let target = args.get(2).unwrap().to_string();

                        collector.insert(target, script_path);
                    } else if first.as_str() == "-r" {
                       if let Some(second) = args.get(1) {
                        collector.remove(second);
                       }
                    }
                    
                    
                    else {

                         let second = args.get(1).unwrap();

                        println!("complete: {second}: no completion specification");
                    }
                }
            }

            "jobs" => {
    for job in job_entries.iter_mut() {
        if let Ok(Some(status)) = job.child.try_wait() {
            if status.success() {
                job.status = "Done".to_string();
            }
        }
    }

    let snapshot: Vec<(u64, String, String)> = job_entries
        .iter()
        .map(|job| {
            let cmd = if job.status == "Done" {
                job.done_command_string.clone()
            } else {
                job.original_command_string.clone()
            };
            (job.number, job.status.clone(), cmd)
        })
        .collect();

    job_entries.retain(|job| job.status != "Done");

    let mut remaining_numbers: Vec<u64> = job_entries.iter().map(|job| job.number).collect();
    remaining_numbers.sort_by(|a, b| b.cmp(a));
    let highest = remaining_numbers.first().copied();
    let second_highest = remaining_numbers.get(1).copied();

    for (num, status, cmd) in snapshot {
        let marker = if Some(num) == highest {
            "+"
        } else if Some(num) == second_highest {
            "-"
        } else {
            " "
        };

        println!("[{}]{}  {:<24}  {}", num, marker, status, cmd);
    }
}

"history" => {

    let arg_r = args.get(0);

    let file_path = args.get(1);


    match arg_r {
        
        Some(first) => {
            if first.as_str() == "-r" {
                
                  match file_path {
                    Some(raw_path) => {
                        

                         let path = std::path::Path::new(&raw_path);

                let string_path = std::fs::read_to_string(path);

                 match string_path {
                    Ok(file_content) => {
                       for line in file_content.lines() {
                        if !line.trim().is_empty() {
                            storage.push(line.trim().to_owned());

                            
                        } 
                        
                        
                       }
                       continue;


                    }
                    Err(_) => {
                        eprintln!("Error");
                        continue;
                    }
                }
                    }

                    None => {
                        eprintln!("Error");
                        continue;

                    }

                    

                };

               
               
            } else if first.as_str() == "-w" {
                            match file_path {
                                 Some(raw_path) => {
                        

                         let path = std::path::Path::new(&raw_path);

                       let mut contents =   storage.join("\n");

                       if !storage.is_empty() {
                        contents.push_str("\n");
                       }

                       let result =   std::fs::write(path, contents);

                       match result {
                        Ok(()) => {

                        }

                        Err(_) => {
                            eprintln!("Error");
                        }
                       }

                       continue;

                            }

                            None => {
                                eprintln!("Error");
                                continue;
                            }
                        }
                        } else if first.as_str() == "-a" {
                            match file_path {
                    Some(raw_path) => {
                        

                         let path = std::path::Path::new(&raw_path);

                         let option = std::fs::OpenOptions::new().create(true).append(true).open(path);

                         match option {
                            Ok(mut file) => {
                             let start =    flushed_count.min(storage.len());

                                let mut write_failed = false;
                            for item in    storage[start..].iter() {
                               match std::io::Write::write_all(&mut file, item.as_bytes()) {
                                Ok(()) => {}

                                Err(_) => {
                                    write_failed = true;

                                   break;                                }
                               }

                              match   std::io::Write::write_all(&mut file, b"\n") {
                                Ok(()) => {}

                                Err(_) => {
                                   write_failed = true;

                                   break;

                                }
                              }
                               }

                             if !write_failed {
                                match file.flush() {
                                Ok(()) => {
                                    flushed_count = storage.len();

                                    
                                }

                                Err(_) => {
                                    write_failed = true;

                                  
                                }
                             }
                             }


                             if write_failed {
                                eprintln!("Error")
                             }

                             
                             
                             continue;
                            }

                            Err(_) => {
                                eprintln!("Error");
                                continue;
                            }
                         }

                    }

                    None => {
                        eprintln!("Error");
                        continue;

                    }

                    

                };
                        } 
            
            else {
                let count = first.as_str().parse::<usize>();

                match count {
                    Ok(n) => {
                        let starting_index = storage.len().saturating_sub(n);

                      for (i,entry) in storage.iter().enumerate().skip(starting_index)
  {
    println!("{:>5}  {entry}", i + 1)
                      }
                      
                        
                    }

                    Err(_) => {
                        eprintln!("Error");
                        continue;
                    }
                }
            }


        }


        None => {
            for (i,entry) in storage.iter().enumerate().skip(0)
  {
    println!("{:>5}  {entry}", i + 1)
                      } 
                        
        }
    }



    

   
    
} 
    "declare" => {
        let mut print_mode = false;

        let mut after_double_dash = false;

        let mut had_error = false;

        let mut operands: Vec<&str> = Vec::new();

        
        for item in args.iter() {
            if !after_double_dash && item == "--" {
                after_double_dash = true;
            } else if !after_double_dash && item == "-p" {
               print_mode = true;
            } else if !after_double_dash && item.starts_with('-')  {
               eprintln!("Error");
                had_error = true;
                break;
            } else {
                operands.push(item.as_str());
            }
        }

       if ! had_error {
        if print_mode {
            if operands.is_empty() {

                
                    for (key, value) in store.iter() {
                    println!("declare -- {key}=\"{value}\"");
                }
                
                
            } else {
                for name in &operands {
                match store.get(*name) {
                   Some(val) => {
                    println!("declare -- {name}=\"{val}\"");
                    
                   } 

                   None => {
                    eprintln!("declare: {name}: not found");
                    had_error = true;

                   }
                }
            }
            }
        } else  {
            for operand in operands {
               match operand.split_once('=') {
                Some((name, val)) => {
                    
                        if is_valid_ident(name) {
                            store.insert(name.to_owned(), val.to_owned());
                        } else {
                            eprintln!("declare: `{operand}': not a valid identifier");
had_error = true;

                        }

                        
                    
                }

                None => {
                    eprintln!("Error");
                    had_error = true;
                }
               }

            }
        }
    }
    

    continue;
}

_ => {
               
                let path = std::env::var("PATH").unwrap_or_default();
                let delimiter = if cfg!(windows) { ';' } else { ':' };
                let mut executable_path = None;

               if (command.contains('/') || command.contains('\\')) && std::path::Path::new(command).is_file() {
    executable_path = Some(command.to_string());
}
                if executable_path.is_none() {
                     for dir in path.split(delimiter) {
                    let mut full_path = format!("{dir}/{command}");
                    let file_path = std::path::Path::new(&full_path);
                    let mut exists = file_path.exists();

                    // Windows local fallback: check for .exe if the base file doesn't exist
                    if !exists && cfg!(windows) {
                        let exe_path = format!("{dir}/{command}.exe");
                        if std::path::Path::new(&exe_path).exists() {
                            full_path = exe_path;
                            exists = true;
                        }
                    }

                    if exists {
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::PermissionsExt;
                            if let Ok(metadata) = std::fs::metadata(&full_path) {
                                if metadata.permissions().mode() & 0o111 == 0 {
                                    continue;
                                }
                            } else {
                                continue;
                            }
                        }
                        executable_path = Some(full_path);
                        break;
                    }
                }

                }

               
                if let Some(exec_path) = executable_path {
                    let mut cmd = Command::new(&exec_path);
                    cmd.args(args);

                    // Handle standard output redirection (> or 1>)
                    match redirect_file {
                        Some(ref file) => {
                            cmd.stdout(std::process::Stdio::from(
                                file.try_clone().expect("Failed to clone file"),
                            ));
                        }
                        None => {

                            cmd.stdout(std::process::Stdio::inherit());

                            
                            

                        }
                    }

                    // Handle standard error redirection (2>)
                    match stderr_redirect_file {
                        Some(ref file) => {
                            cmd.stderr(std::process::Stdio::from(
                                file.try_clone().expect("Failed to clone file"),
                            ));
                        }
                        None => {
                            cmd.stderr(std::process::Stdio::inherit());

                        }
                    }

                    match cmd.spawn() {
                        Ok(mut child) => {
                            if is_background {
                             let result =    if job_entries.is_empty() {
                                    1
                                } else {
                                   job_entries.iter().map(|job| job.number).max().unwrap_or(0) + 1
                                };
                                println!("[{}] {}", result, child.id());

                             let (command_with_amp, command_without_amp) = if args.is_empty() {
    (format!("{command} &"), format!("{command}"))
} else {
    let joined_args = args.join(" ");
    (
        format!("{command} {joined_args} &"),
        format!("{command} {joined_args}"),
    )
};
                                let entry = JobStorage {
                                    original_command_string: command_with_amp,
                                    done_command_string: command_without_amp,
                                    status : "Running".to_string(),
                                    number: result,
                                    process_id: child.id(), child
                                };

                                job_entries.push(entry);

                            } else {
                                let _ = child.wait();
                            }
                        }

                        Err(_) => {
                            println!("{}: failed to execute", command)
                        }
                    }
                } else {
                    println!("{}: not found", command);
                }
            }
        }
    }
}
