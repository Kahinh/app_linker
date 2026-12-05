// Fluent System Icons (MIT) : seules les icônes importées ici entrent dans le bundle.
import add from '@fluentui/svg-icons/icons/add_20_regular.svg?raw';
import apps from '@fluentui/svg-icons/icons/apps_20_regular.svg?raw';
import arrowUp from '@fluentui/svg-icons/icons/arrow_up_20_regular.svg?raw';
import arrowRight from '@fluentui/svg-icons/icons/arrow_right_20_regular.svg?raw';
import arrowDownload from '@fluentui/svg-icons/icons/arrow_download_20_regular.svg?raw';
import arrowRepeat from '@fluentui/svg-icons/icons/arrow_repeat_all_20_regular.svg?raw';
import camera from '@fluentui/svg-icons/icons/camera_20_regular.svg?raw';
import copy from '@fluentui/svg-icons/icons/copy_20_regular.svg?raw';
import checkmark from '@fluentui/svg-icons/icons/checkmark_20_regular.svg?raw';
import chevronDown from '@fluentui/svg-icons/icons/chevron_down_20_regular.svg?raw';
import chevronRight from '@fluentui/svg-icons/icons/chevron_right_20_regular.svg?raw';
import chevronUp from '@fluentui/svg-icons/icons/chevron_up_20_regular.svg?raw';
import deleteIcon from '@fluentui/svg-icons/icons/delete_20_regular.svg?raw';
import dismiss from '@fluentui/svg-icons/icons/dismiss_20_regular.svg?raw';
import folderOpen from '@fluentui/svg-icons/icons/folder_open_20_regular.svg?raw';
import desktop from '@fluentui/svg-icons/icons/desktop_20_regular.svg?raw';
import edit from '@fluentui/svg-icons/icons/edit_20_regular.svg?raw';
import errorCircle from '@fluentui/svg-icons/icons/error_circle_20_regular.svg?raw';
import globe from '@fluentui/svg-icons/icons/globe_20_regular.svg?raw';
import history from '@fluentui/svg-icons/icons/history_20_regular.svg?raw';
import link from '@fluentui/svg-icons/icons/link_20_regular.svg?raw';
import info from '@fluentui/svg-icons/icons/info_20_regular.svg?raw';
import more from '@fluentui/svg-icons/icons/more_horizontal_20_regular.svg?raw';
import reorder from '@fluentui/svg-icons/icons/re_order_dots_vertical_20_regular.svg?raw';
import open from '@fluentui/svg-icons/icons/open_20_regular.svg?raw';
import search from '@fluentui/svg-icons/icons/search_20_regular.svg?raw';
import settings from '@fluentui/svg-icons/icons/settings_20_regular.svg?raw';
import warning from '@fluentui/svg-icons/icons/warning_20_regular.svg?raw';

export const icons = {
  add,
  apps,
  arrowRight,
  arrowDownload,
  arrowRepeat,
  arrowUp,
  camera,
  checkmark,
  copy,
  chevronDown,
  chevronRight,
  chevronUp,
  delete: deleteIcon,
  desktop,
  dismiss,
  edit,
  errorCircle,
  folderOpen,
  globe,
  history,
  info,
  link,
  more,
  open,
  reorder,
  search,
  settings,
  warning,
} as const;

export type IconName = keyof typeof icons;
