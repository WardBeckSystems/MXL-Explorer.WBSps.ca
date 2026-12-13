// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Build step: this plugin's own endpoint catalogue (wbs_plugin::endpoints!() reads it).

fn main() {
    wbs_plugin_build::endpoints();
}
