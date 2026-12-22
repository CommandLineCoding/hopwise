# Community labs

Anyone can add a lab with a pull request. There is no upload server: a lab is a
`.clc` file in this folder and an entry in `labs.toml`.

## Adding a lab

1. Build the lab in Hopwise. Choose Save, keep the .clc option and save it.
2. Put the file in this folder. Use a short lowercase name with dashes, such as
   `static-routes-three-subnets.clc`.
3. Add a block to `labs.toml`:

   ```toml
   [[lab]]
   file = "static-routes-three-subnets.clc"
   title = "Static routes across three subnets"
   author = "your-github-username"
   unit = 3
   summary = "Three subnets, two routers, and the routes that join them."
   ```

4. Run `pnpm test` in `web/`. It opens every lab file and checks that each one
   has an entry here and each entry has a file.
5. Open the pull request.

## Fields

| Field | Required | Notes |
| --- | --- | --- |
| `file` | yes | File name in this folder, ending in `.clc`. |
| `title` | yes | Up to 60 characters. |
| `author` | yes | A GitHub user name. |
| `unit` | yes | The syllabus unit as a number: 1 Basics, 2 Data link, 3 Network, 4 Transport, 5 Application. Write it without quotes. |
| `summary` | no | One or two sentences on what the lab shows. Up to 200 characters. |

A lab can use only the devices this version of Hopwise has. The test fails if a
file uses something else.
