import common from './common.json'
import activity from './activity.json'
import backlog from './backlog.json'
import team from './team.json'
import settings from './settings.json'
import artifacts from './artifacts.json'
import agents from './agents.json'
import states from './states.json'

export default {
  ...common,
  ...activity,
  ...backlog,
  ...team,
  ...settings,
  ...artifacts,
  ...agents,
  ...states,
}
